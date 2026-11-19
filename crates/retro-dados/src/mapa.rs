//! Mapas: o arquivo do cliente (`data/maps/<id>_<data>X.swf`), a decifração do texto das células com a chave que o
//! servidor manda, e a leitura de cada célula. Detalhes em `ESPECIFICACOES/03-mapa.md`.

use crate::avm1::variaveis_do_arquivo;
use crate::erro::ErroDeDados;
use crate::swf::ArquivoSwf;
use crate::valor::Valor;
use std::collections::BTreeMap;

/// Os 64 símbolos usados nas células.
pub const ALFABETO: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";

fn indice(b: u8) -> Option<u8> {
    ALFABETO.iter().position(|a| *a == b).map(|p| p as u8)
}

/// O que o arquivo de mapa declara.
#[derive(Debug, Clone, PartialEq)]
pub struct ArquivoDeMapa {
    pub id: u32,
    pub largura: u32,
    pub altura: u32,
    pub fundo: i64,
    pub ambiente: i64,
    pub musica: i64,
    pub ao_ar_livre: bool,
    pub capacidades: i64,
    /// Texto das células como está no arquivo: hexadecimal cifrado.
    pub dados_cifrados: String,
    /// Todas as variáveis, inclusive as que não têm campo próprio acima.
    pub variaveis: BTreeMap<String, Valor>,
}

impl ArquivoDeMapa {
    pub fn ler(bytes: &[u8]) -> Result<Self, ErroDeDados> {
        let v = variaveis_do_arquivo(&ArquivoSwf::ler(bytes)?)?;
        let int = |k: &'static str| v.get(k).and_then(Valor::como_inteiro).ok_or(ErroDeDados::CampoAusente(k));
        let opc = |k: &str| v.get(k).and_then(Valor::como_inteiro).unwrap_or(0);
        Ok(ArquivoDeMapa {
            id: int("id")? as u32,
            largura: int("width")? as u32,
            altura: int("height")? as u32,
            fundo: opc("backgroundNum"),
            ambiente: opc("ambianceId"),
            musica: opc("musicId"),
            ao_ar_livre: v.get("bOutdoor").and_then(Valor::como_booleano).unwrap_or(false),
            capacidades: opc("capabilities"),
            dados_cifrados: v.get("mapData").map(|d| d.to_string()).ok_or(ErroDeDados::CampoAusente("mapData"))?,
            variaveis: v,
        })
    }

    pub fn abrir(caminho: impl AsRef<std::path::Path>) -> Result<Self, ErroDeDados> {
        Self::ler(&std::fs::read(caminho)?)
    }

    /// Decifra e lê as células.
    pub fn celulas(&self, chave_hex: &str) -> Result<Vec<Celula>, ErroDeDados> {
        ler_celulas(&decifrar(&self.dados_cifrados, chave_hex)?)
    }

    /// Número de células mais comum para estas dimensões (linhas alternadas de `largura` e `largura - 1`).
    /// Há mapas com outro número; trate como referência, não como regra.
    pub fn celulas_esperadas(&self) -> u32 {
        self.largura * self.altura + self.largura.saturating_sub(1) * self.altura.saturating_sub(1)
    }
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Desfaz `%XX`; sequências inválidas ficam como estão. Cada byte vira um caractere (Latin-1).
fn desescapar(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(a * 16 + c);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// Escapa como a função de escape da linguagem do cliente: letras, dígitos e `@*_+-./` ficam, o resto vira `%XX`.
/// (Os arquivos reais confirmam que `-` e `_` não são escapados.) Usado para montar dados cifrados sintéticos.
fn escapar(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    for &c in b {
        if c.is_ascii_alphanumeric() || b"@*_+-./".contains(&c) {
            out.push(c);
        } else {
            out.extend_from_slice(format!("%{c:02X}").as_bytes());
        }
    }
    out
}

/// Bytes da chave: pares hexadecimais viram bytes (um dígito solto no fim vale sozinho), depois `%XX` é desfeito.
fn preparar_chave(chave_hex: &str) -> Result<Vec<u8>, ErroDeDados> {
    let b = chave_hex.as_bytes();
    let mut bytes = Vec::with_capacity(b.len() / 2 + 1);
    for (i, par) in b.chunks(2).enumerate() {
        let mut v = 0u8;
        for &x in par {
            v = v * 16 + hex(x).ok_or(ErroDeDados::NaoEHexadecimal(i * 2))?;
        }
        bytes.push(v);
    }
    let k = desescapar(&bytes);
    if k.is_empty() {
        return Err(ErroDeDados::ChaveVazia);
    }
    Ok(k)
}

/// Deslocamento inicial na chave: soma dos (byte mod 16) da chave, mod 16, vezes 2.
fn deslocamento(k: &[u8]) -> usize {
    (k.iter().map(|b| usize::from(b % 16)).sum::<usize>() % 16) * 2
}

/// Decifra o texto das células: cada par hexadecimal i vira um byte, que faz "ou exclusivo" com o byte
/// (i + deslocamento) mod tamanho da chave; o resultado é desescapado. Confere que só sobraram símbolos do alfabeto.
pub fn decifrar(dados_hex: &str, chave_hex: &str) -> Result<String, ErroDeDados> {
    let k = preparar_chave(chave_hex)?;
    let c = deslocamento(&k);
    let b = dados_hex.as_bytes();
    let mut x = Vec::with_capacity(b.len() / 2);
    for (i, par) in b.chunks_exact(2).enumerate() {
        let v = hex(par[0]).zip(hex(par[1])).map(|(a, d)| a * 16 + d).ok_or(ErroDeDados::NaoEHexadecimal(i * 2))?;
        x.push(v ^ k[(i + c) % k.len()]);
    }
    let claro = desescapar(&x);
    if let Some(p) = claro.iter().position(|b| indice(*b).is_none()) {
        return Err(ErroDeDados::ForaDoAlfabeto { posicao: p });
    }
    Ok(claro.into_iter().map(char::from).collect())
}

/// Caminho inverso de [`decifrar`], para montar mapas sintéticos.
pub fn cifrar(claro: &str, chave_hex: &str) -> Result<String, ErroDeDados> {
    let k = preparar_chave(chave_hex)?;
    let c = deslocamento(&k);
    let e = escapar(claro.as_bytes());
    let mut out = String::with_capacity(e.len() * 2);
    for (i, b) in e.iter().enumerate() {
        let v = b ^ k[(i + c) % k.len()];
        out.push(char::from(b"0123456789abcdef"[usize::from(v >> 4)]));
        out.push(char::from(b"0123456789abcdef"[usize::from(v & 15)]));
    }
    Ok(out)
}

/// Uma célula: 10 símbolos do alfabeto, cada um com 6 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Celula {
    /// Os 10 valores de 0 a 63, como vieram.
    pub bruto: [u8; 10],
}

/// Campos de uma célula, para montar células sintéticas e para leitura legível.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CamposDaCelula {
    pub ativa: bool,
    pub linha_de_visao: bool,
    /// 0 = não anda; outros valores são tipos de chão andável (4 é o comum).
    pub movimento: u8,
    pub altura: u8,
    pub inclinacao: u8,
    pub chao: u16,
    pub objeto1: u16,
    pub objeto2: u16,
    pub interativo: bool,
}

impl Celula {
    pub fn de_texto(t: &[u8]) -> Result<Self, ErroDeDados> {
        let mut bruto = [0u8; 10];
        for (i, b) in t.iter().take(10).enumerate() {
            bruto[i] = indice(*b).ok_or(ErroDeDados::ForaDoAlfabeto { posicao: i })?;
        }
        if t.len() != 10 {
            return Err(ErroDeDados::TamanhoDeCelulas(t.len()));
        }
        Ok(Celula { bruto })
    }

    pub fn texto(&self) -> String {
        self.bruto.iter().map(|v| ALFABETO[usize::from(*v)] as char).collect()
    }

    pub fn campos(&self) -> CamposDaCelula {
        let d = self.bruto.map(u16::from);
        CamposDaCelula {
            ativa: d[0] & 0x20 != 0,
            linha_de_visao: d[0] & 1 != 0,
            movimento: ((d[2] & 0x38) >> 3) as u8,
            altura: (d[1] & 0x0F) as u8,
            inclinacao: ((d[4] & 0x3C) >> 2) as u8,
            chao: ((d[0] & 0x18) << 6) | ((d[2] & 7) << 6) | d[3],
            objeto1: ((d[0] & 4) << 11) | ((d[4] & 1) << 12) | (d[5] << 6) | d[6],
            objeto2: ((d[0] & 2) << 12) | ((d[7] & 1) << 12) | (d[8] << 6) | d[9],
            interativo: d[7] & 2 != 0,
        }
    }

    /// Monta a célula a partir dos campos (bits que os campos não cobrem ficam zerados).
    pub fn montar(c: &CamposDaCelula) -> Self {
        let mut d = [0u16; 10];
        d[0] = (u16::from(c.ativa) << 5)
            | ((c.chao >> 6) & 0x18)
            | ((c.objeto1 >> 11) & 4)
            | ((c.objeto2 >> 12) & 2)
            | u16::from(c.linha_de_visao);
        d[1] = u16::from(c.altura) & 0x0F;
        d[2] = ((u16::from(c.movimento) & 7) << 3) | ((c.chao >> 6) & 7);
        d[3] = c.chao & 63;
        d[4] = ((u16::from(c.inclinacao) & 15) << 2) | ((c.objeto1 >> 12) & 1);
        d[5] = (c.objeto1 >> 6) & 63;
        d[6] = c.objeto1 & 63;
        d[7] = (u16::from(c.interativo) << 1) | ((c.objeto2 >> 12) & 1);
        d[8] = (c.objeto2 >> 6) & 63;
        d[9] = c.objeto2 & 63;
        Celula { bruto: d.map(|v| v as u8) }
    }

    pub fn andavel(&self) -> bool {
        let c = self.campos();
        c.ativa && c.movimento > 0
    }
}

/// Giro e espelhamento das camadas de uma célula (bits que [`CamposDaCelula`] não cobre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CamadasDaCelula {
    /// Giro do chão, em quartos de volta (0 a 3).
    pub giro_do_chao: u8,
    pub chao_espelhado: bool,
    /// Giro do objeto 1, em quartos de volta (0 a 3).
    pub giro_do_objeto1: u8,
    pub objeto1_espelhado: bool,
    pub objeto2_espelhado: bool,
}

impl Celula {
    /// Giro e espelhamento: chão em `d1 & 0x30` e `d4 & 0x02`; objeto 1 em `d7 & 0x30` e `d7 & 0x08`; objeto 2
    /// espelhado em `d7 & 0x04`. Ver `ESPECIFICACOES/03-mapa.md`.
    pub fn camadas(&self) -> CamadasDaCelula {
        let d = self.bruto;
        CamadasDaCelula {
            giro_do_chao: (d[1] & 0x30) >> 4,
            chao_espelhado: d[4] & 2 != 0,
            giro_do_objeto1: (d[7] & 0x30) >> 4,
            objeto1_espelhado: d[7] & 8 != 0,
            objeto2_espelhado: d[7] & 4 != 0,
        }
    }

    /// Mesma célula com outro giro e espelhamento (para montar mapas sintéticos).
    pub fn com_camadas(mut self, c: &CamadasDaCelula) -> Self {
        let d = &mut self.bruto;
        d[1] = (d[1] & !0x30) | ((c.giro_do_chao & 3) << 4);
        d[4] = (d[4] & !2) | (u8::from(c.chao_espelhado) << 1);
        d[7] = (d[7] & !0x3C)
            | ((c.giro_do_objeto1 & 3) << 4)
            | (u8::from(c.objeto1_espelhado) << 3)
            | (u8::from(c.objeto2_espelhado) << 2);
        self
    }
}

/// Corta o texto claro em células.
pub fn ler_celulas(claro: &str) -> Result<Vec<Celula>, ErroDeDados> {
    let b = claro.as_bytes();
    if b.len() % 10 != 0 {
        return Err(ErroDeDados::TamanhoDeCelulas(b.len()));
    }
    b.chunks_exact(10).map(Celula::de_texto).collect()
}

/// Posição de desenho do centro da célula, em pixels do cliente original: linhas alternadas de `largura` e
/// `largura - 1` células; cada célula tem 53 de largura e 27 de altura (meia altura 13,5 por linha), as linhas
/// ímpares deslocadas meia célula; cada nível de altura acima de 7 sobe 20.
pub fn posicao_na_tela(indice: usize, largura: u32, altura_da_celula: u8) -> (f32, f32) {
    let w = largura.max(1) as usize;
    let par = 2 * w - 1;
    let (bloco, resto) = (indice / par, indice % par);
    let (linha, coluna) = if resto < w { (2 * bloco, resto) } else { (2 * bloco + 1, resto - w) };
    let x = coluna as f32 * 53.0 + if linha % 2 == 1 { 26.5 } else { 0.0 };
    let y = linha as f32 * 13.5 - (f32::from(altura_da_celula) - 7.0) * 20.0;
    (x, y)
}
