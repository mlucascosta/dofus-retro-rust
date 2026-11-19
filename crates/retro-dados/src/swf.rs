//! Contêiner Flash: cabeçalho, descompressão e blocos.
//!
//! Cabeçalho de 8 bytes: assinatura (`FWS` sem compressão, `CWS` com zlib), versão, tamanho total (u32 LE).
//! Depois (descomprimido): retângulo da tela (tamanho variável: 5 bits dizem quantos bits tem cada um dos 4
//! números), taxa de quadros (u16) e número de quadros (u16), e então os blocos. Cada bloco começa com um u16 LE:
//! os 10 bits altos são o tipo e os 6 baixos o tamanho; tamanho 63 quer dizer que o tamanho verdadeiro vem num u32 LE.

use crate::erro::ErroDeDados;
use flate2::read::ZlibDecoder;
use std::io::Read;

/// Tipo de bloco com código de quadro (DoAction).
pub const BLOCO_CODIGO: u16 = 12;
/// Tipo de bloco com código de inicialização (DoInitAction).
pub const BLOCO_CODIGO_INICIAL: u16 = 59;
/// Fim dos blocos.
pub const BLOCO_FIM: u16 = 0;

#[derive(Debug, Clone)]
pub struct ArquivoSwf {
    pub versao: u8,
    pub comprimido: bool,
    /// Tudo depois do cabeçalho de 8 bytes, já descomprimido.
    corpo: Vec<u8>,
    inicio_dos_blocos: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bloco<'a> {
    pub tipo: u16,
    pub dados: &'a [u8],
}

impl ArquivoSwf {
    pub fn ler(bytes: &[u8]) -> Result<Self, ErroDeDados> {
        if bytes.len() < 8 {
            return Err(ErroDeDados::NaoESwf);
        }
        let comprimido = match &bytes[..3] {
            b"FWS" => false,
            b"CWS" => true,
            b"ZWS" => return Err(ErroDeDados::CompressaoNaoSuportada),
            _ => return Err(ErroDeDados::NaoESwf),
        };
        let versao = bytes[3];
        let corpo = if comprimido {
            let mut v = Vec::new();
            ZlibDecoder::new(&bytes[8..]).read_to_end(&mut v).map_err(|e| ErroDeDados::Descompressao(e.to_string()))?;
            v
        } else {
            bytes[8..].to_vec()
        };
        let primeiro = *corpo.first().ok_or(ErroDeDados::Truncado("retângulo da tela"))?;
        let bits = usize::from(primeiro >> 3);
        let inicio_dos_blocos = (5 + 4 * bits).div_ceil(8) + 4;
        if inicio_dos_blocos > corpo.len() {
            return Err(ErroDeDados::Truncado("cabeçalho"));
        }
        Ok(ArquivoSwf { versao, comprimido, corpo, inicio_dos_blocos })
    }

    pub fn abrir(caminho: impl AsRef<std::path::Path>) -> Result<Self, ErroDeDados> {
        Self::ler(&std::fs::read(caminho)?)
    }

    /// Blocos do nível de cima, na ordem do arquivo, até o bloco de fim.
    pub fn blocos(&self) -> Blocos<'_> {
        Blocos { dados: &self.corpo, pos: self.inicio_dos_blocos, acabou: false }
    }
}

/// Percorre blocos numa fatia de bytes (serve também para o conteúdo de um sprite).
pub struct Blocos<'a> {
    dados: &'a [u8],
    pos: usize,
    acabou: bool,
}

impl<'a> Blocos<'a> {
    pub fn em(dados: &'a [u8]) -> Self {
        Blocos { dados, pos: 0, acabou: false }
    }
}

impl<'a> Iterator for Blocos<'a> {
    type Item = Result<Bloco<'a>, ErroDeDados>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.acabou || self.pos + 2 > self.dados.len() {
            return None;
        }
        let h = u16::from_le_bytes([self.dados[self.pos], self.dados[self.pos + 1]]);
        self.pos += 2;
        let tipo = h >> 6;
        let mut tam = usize::from(h & 63);
        if tam == 63 {
            let Some(b) = self.dados.get(self.pos..self.pos + 4) else {
                self.acabou = true;
                return Some(Err(ErroDeDados::Truncado("tamanho longo de bloco")));
            };
            tam = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
            self.pos += 4;
        }
        let Some(dados) = self.dados.get(self.pos..self.pos + tam) else {
            self.acabou = true;
            return Some(Err(ErroDeDados::Truncado("dados de bloco")));
        };
        self.pos += tam;
        if tipo == BLOCO_FIM {
            self.acabou = true;
        }
        Some(Ok(Bloco { tipo, dados }))
    }
}

/// Montagem de arquivos Flash e de código simples. Serve para gerar arquivos sintéticos nos testes e,
/// no futuro, para gravar arquivos de dados próprios.
pub mod escrita {
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    /// Monta um arquivo com os blocos dados (o bloco de fim é acrescentado).
    pub fn montar_swf(versao: u8, comprimir: bool, blocos: &[(u16, Vec<u8>)]) -> Vec<u8> {
        // retângulo vazio com 0 bits por número: 1 byte; taxa 24.0 (8.8), 1 quadro
        let mut corpo = vec![0u8, 0, 24, 1, 0];
        for (tipo, dados) in blocos {
            bloco(&mut corpo, *tipo, dados);
        }
        bloco(&mut corpo, 0, &[]);
        let total = (corpo.len() + 8) as u32;
        let mut out = Vec::new();
        out.extend_from_slice(if comprimir { b"CWS" } else { b"FWS" });
        out.push(versao);
        out.extend_from_slice(&total.to_le_bytes());
        if comprimir {
            let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
            z.write_all(&corpo).expect("escrever em memória não falha");
            out.extend(z.finish().expect("escrever em memória não falha"));
        } else {
            out.extend(corpo);
        }
        out
    }

    fn bloco(out: &mut Vec<u8>, tipo: u16, dados: &[u8]) {
        if dados.len() < 63 {
            out.extend_from_slice(&((tipo << 6) | dados.len() as u16).to_le_bytes());
        } else {
            out.extend_from_slice(&((tipo << 6) | 63).to_le_bytes());
            out.extend_from_slice(&(dados.len() as u32).to_le_bytes());
        }
        out.extend_from_slice(dados);
    }

    /// Valores que o montador de código sabe empilhar.
    #[derive(Debug, Clone)]
    pub enum Literal {
        Texto(String),
        Inteiro(i32),
        Numero(f64),
        Booleano(bool),
        Nulo,
        Indefinido,
        /// Índice na tabela de constantes.
        Constante(u16),
    }

    /// Montador de código: cada método acrescenta uma instrução.
    #[derive(Debug, Default, Clone)]
    pub struct Codigo(pub Vec<u8>);

    impl Codigo {
        pub fn new() -> Self {
            Self::default()
        }
        fn instrucao(&mut self, op: u8, dados: &[u8]) -> &mut Self {
            self.0.push(op);
            if op >= 0x80 {
                self.0.extend_from_slice(&(dados.len() as u16).to_le_bytes());
                self.0.extend_from_slice(dados);
            }
            self
        }
        pub fn constantes(&mut self, textos: &[&str]) -> &mut Self {
            let mut d = (textos.len() as u16).to_le_bytes().to_vec();
            for t in textos {
                d.extend_from_slice(t.as_bytes());
                d.push(0);
            }
            self.instrucao(0x88, &d)
        }
        pub fn empilhar(&mut self, valores: &[Literal]) -> &mut Self {
            let mut d = Vec::new();
            for v in valores {
                match v {
                    Literal::Texto(t) => {
                        d.push(0);
                        d.extend_from_slice(t.as_bytes());
                        d.push(0);
                    }
                    Literal::Numero(n) => {
                        // número de 8 bytes com as duas metades trocadas, como no formato
                        let b = n.to_le_bytes();
                        d.push(6);
                        d.extend_from_slice(&b[4..]);
                        d.extend_from_slice(&b[..4]);
                    }
                    Literal::Nulo => d.push(2),
                    Literal::Indefinido => d.push(3),
                    Literal::Booleano(b) => d.extend_from_slice(&[5, u8::from(*b)]),
                    Literal::Inteiro(i) => {
                        d.push(7);
                        d.extend_from_slice(&i.to_le_bytes());
                    }
                    Literal::Constante(i) if *i < 256 => d.extend_from_slice(&[8, *i as u8]),
                    Literal::Constante(i) => {
                        d.push(9);
                        d.extend_from_slice(&i.to_le_bytes());
                    }
                }
            }
            self.instrucao(0x96, &d)
        }
        pub fn texto(&mut self, t: &str) -> &mut Self {
            self.empilhar(&[Literal::Texto(t.to_owned())])
        }
        pub fn inteiro(&mut self, i: i32) -> &mut Self {
            self.empilhar(&[Literal::Inteiro(i)])
        }
        /// nome = (topo da pilha); antes, empilhe o nome e depois o valor.
        pub fn gravar_variavel(&mut self) -> &mut Self {
            self.instrucao(0x1D, &[])
        }
        pub fn ler_variavel(&mut self) -> &mut Self {
            self.instrucao(0x1C, &[])
        }
        pub fn gravar_membro(&mut self) -> &mut Self {
            self.instrucao(0x4F, &[])
        }
        pub fn ler_membro(&mut self) -> &mut Self {
            self.instrucao(0x4E, &[])
        }
        pub fn montar_lista(&mut self) -> &mut Self {
            self.instrucao(0x42, &[])
        }
        pub fn montar_objeto(&mut self) -> &mut Self {
            self.instrucao(0x43, &[])
        }
        pub fn novo_objeto(&mut self) -> &mut Self {
            self.instrucao(0x40, &[])
        }
        pub fn somar(&mut self) -> &mut Self {
            self.instrucao(0x47, &[])
        }
        pub fn descartar(&mut self) -> &mut Self {
            self.instrucao(0x17, &[])
        }
        pub fn fim(&mut self) -> Vec<u8> {
            self.instrucao(0x00, &[]);
            std::mem::take(&mut self.0)
        }
    }

    /// Atalho: código que grava cada (nome, texto) como variável.
    pub fn codigo_de_variaveis(pares: &[(&str, Literal)]) -> Vec<u8> {
        let mut c = Codigo::new();
        for (nome, v) in pares {
            c.empilhar(&[Literal::Texto((*nome).to_owned()), v.clone()]).gravar_variavel();
        }
        c.fim()
    }
}
