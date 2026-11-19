//! Executor do código dos arquivos de dados.
//!
//! Os arquivos de idioma e de mapa trazem um único tipo de código: empilha valores, monta listas e objetos e grava
//! variáveis e campos. Não há saltos nem funções próprias. Este executor faz só isso; qualquer instrução fora desse
//! conjunto dá [`ErroDeDados::InstrucaoNaoSuportada`] (para nunca devolver dado errado em silêncio).
//!
//! Formato de uma instrução: 1 byte de código; se o código for 0x80 ou maior, vem um u16 LE com o tamanho dos dados
//! e os dados. O código 0x00 encerra o bloco.

use crate::erro::ErroDeDados;
use crate::valor::Valor;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
enum V {
    Simples(Valor),
    Ref(usize),
}

#[derive(Debug)]
enum Caixa {
    Objeto(BTreeMap<String, V>),
    Lista(Vec<V>),
}

/// Estado do executor. Vários blocos de código do mesmo arquivo compartilham as variáveis.
#[derive(Debug, Default)]
pub struct Maquina {
    variaveis: BTreeMap<String, V>,
    caixas: Vec<Caixa>,
    pilha: Vec<V>,
    constantes: Vec<String>,
    /// Caixa do objeto `this` (o próprio arquivo), criada no primeiro uso.
    raiz: Option<usize>,
}

fn u16_em(d: &[u8], i: usize) -> Result<u16, ErroDeDados> {
    d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(ErroDeDados::Truncado("número de 2 bytes"))
}

fn u32_em(d: &[u8], i: usize) -> Result<[u8; 4], ErroDeDados> {
    d.get(i..i + 4).map(|b| [b[0], b[1], b[2], b[3]]).ok_or(ErroDeDados::Truncado("número de 4 bytes"))
}

impl Maquina {
    pub fn new() -> Self {
        Self::default()
    }

    fn raiz(&mut self) -> usize {
        if let Some(r) = self.raiz {
            return r;
        }
        self.caixas.push(Caixa::Objeto(BTreeMap::new()));
        self.raiz = Some(self.caixas.len() - 1);
        self.caixas.len() - 1
    }

    fn tirar(&mut self) -> Result<V, ErroDeDados> {
        self.pilha.pop().ok_or(ErroDeDados::PilhaVazia)
    }

    fn tirar_numero(&mut self) -> Result<usize, ErroDeDados> {
        let v = self.tirar()?;
        Ok(self.simples(&v).como_inteiro().unwrap_or(0).max(0) as usize)
    }

    fn simples(&self, v: &V) -> Valor {
        match v {
            V::Simples(s) => s.clone(),
            V::Ref(_) => Valor::Texto("[object Object]".into()),
        }
    }

    fn chave(&self, v: &V) -> String {
        self.simples(v).como_chave()
    }

    /// Executa um bloco de código.
    pub fn executar(&mut self, codigo: &[u8]) -> Result<(), ErroDeDados> {
        let mut i = 0;
        while i < codigo.len() {
            let op = codigo[i];
            i += 1;
            let mut dados: &[u8] = &[];
            if op >= 0x80 {
                let n = usize::from(u16_em(codigo, i)?);
                i += 2;
                dados = codigo.get(i..i + n).ok_or(ErroDeDados::Truncado("dados de instrução"))?;
                i += n;
            }
            match op {
                0x00 => break,
                0x88 => self.ler_constantes(dados)?,
                0x96 => self.empilhar(dados)?,
                0x17 => {
                    self.tirar()?;
                }
                0x1C => {
                    let nome = self.tirar()?;
                    let nome = self.chave(&nome);
                    let v = if nome == "this" || nome == "_root" {
                        // `this.campo = valor` nos documentos: o próprio arquivo é o objeto; os campos viram variáveis
                        V::Ref(self.raiz())
                    } else {
                        self.variaveis.get(&nome).cloned().unwrap_or(V::Simples(Valor::Indefinido))
                    };
                    self.pilha.push(v);
                }
                0x1D | 0x3C => {
                    let v = self.tirar()?;
                    let nome = self.tirar()?;
                    let nome = self.chave(&nome);
                    self.variaveis.insert(nome, v);
                }
                0x4E => {
                    let k = self.tirar()?;
                    let o = self.tirar()?;
                    let k = self.chave(&k);
                    let v = match o {
                        V::Ref(r) => match &self.caixas[r] {
                            Caixa::Objeto(m) => m.get(&k).cloned(),
                            Caixa::Lista(l) => match k.as_str() {
                                "length" => Some(V::Simples(Valor::Inteiro(l.len() as i32))),
                                _ => k.parse::<usize>().ok().and_then(|n| l.get(n).cloned()),
                            },
                        },
                        V::Simples(_) => None,
                    };
                    self.pilha.push(v.unwrap_or(V::Simples(Valor::Indefinido)));
                }
                0x4F => {
                    let v = self.tirar()?;
                    let k = self.tirar()?;
                    let o = self.tirar()?;
                    let k = self.chave(&k);
                    if let V::Ref(r) = o {
                        match &mut self.caixas[r] {
                            Caixa::Objeto(m) => {
                                m.insert(k, v);
                            }
                            Caixa::Lista(l) => {
                                if let Ok(n) = k.parse::<usize>() {
                                    if n < 1 << 20 {
                                        if l.len() <= n {
                                            l.resize(n + 1, V::Simples(Valor::Indefinido));
                                        }
                                        l[n] = v;
                                    }
                                }
                            }
                        }
                    }
                }
                0x42 => {
                    let n = self.tirar_numero()?;
                    let mut l = Vec::with_capacity(n);
                    for _ in 0..n {
                        l.push(self.tirar()?);
                    }
                    self.caixas.push(Caixa::Lista(l));
                    self.pilha.push(V::Ref(self.caixas.len() - 1));
                }
                0x43 => {
                    let n = self.tirar_numero()?;
                    let mut m = BTreeMap::new();
                    for _ in 0..n {
                        let v = self.tirar()?;
                        let k = self.tirar()?;
                        m.insert(self.chave(&k), v);
                    }
                    self.caixas.push(Caixa::Objeto(m));
                    self.pilha.push(V::Ref(self.caixas.len() - 1));
                }
                0x40 => {
                    let nome = self.tirar()?;
                    let nome = self.chave(&nome);
                    let n = self.tirar_numero()?;
                    let mut args = Vec::new();
                    for _ in 0..n {
                        args.push(self.tirar()?);
                    }
                    let caixa = if nome == "Array" { Caixa::Lista(args) } else { Caixa::Objeto(BTreeMap::new()) };
                    self.caixas.push(caixa);
                    self.pilha.push(V::Ref(self.caixas.len() - 1));
                }
                0x47 => {
                    let b = self.tirar()?;
                    let a = self.tirar()?;
                    let (a, b) = (self.simples(&a), self.simples(&b));
                    let r = match (&a, &b) {
                        (Valor::Texto(_), _) | (_, Valor::Texto(_)) => Valor::Texto(format!("{a}{b}")),
                        (Valor::Inteiro(x), Valor::Inteiro(y)) => {
                            x.checked_add(*y).map_or(Valor::Numero(f64::from(*x) + f64::from(*y)), Valor::Inteiro)
                        }
                        _ => Valor::Numero(numero(&a) + numero(&b)),
                    };
                    self.pilha.push(V::Simples(r));
                }
                0x4A => {
                    let v = self.tirar()?;
                    let n = numero(&self.simples(&v));
                    self.pilha.push(V::Simples(Valor::Numero(n)));
                }
                0x4B => {
                    let v = self.tirar()?;
                    let t = self.simples(&v).to_string();
                    self.pilha.push(V::Simples(Valor::Texto(t)));
                }
                0x3D => {
                    // chamada de função global: tira nome e argumentos, devolve indefinido
                    self.tirar()?;
                    let n = self.tirar_numero()?;
                    for _ in 0..n {
                        self.tirar()?;
                    }
                    self.pilha.push(V::Simples(Valor::Indefinido));
                }
                0x52 => {
                    // chamada de método (ex.: permissão de domínio): tira nome, objeto e argumentos
                    self.tirar()?;
                    self.tirar()?;
                    let n = self.tirar_numero()?;
                    for _ in 0..n {
                        self.tirar()?;
                    }
                    self.pilha.push(V::Simples(Valor::Indefinido));
                }
                outro => return Err(ErroDeDados::InstrucaoNaoSuportada(outro)),
            }
        }
        Ok(())
    }

    fn ler_constantes(&mut self, d: &[u8]) -> Result<(), ErroDeDados> {
        let n = usize::from(u16_em(d, 0)?);
        self.constantes = d[2..].split(|b| *b == 0).take(n).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
        Ok(())
    }

    fn constante(&self, i: u16) -> Result<V, ErroDeDados> {
        self.constantes
            .get(usize::from(i))
            .map(|s| V::Simples(Valor::Texto(s.clone())))
            .ok_or(ErroDeDados::ConstanteInexistente(i))
    }

    fn empilhar(&mut self, d: &[u8]) -> Result<(), ErroDeDados> {
        let mut j = 0;
        while j < d.len() {
            let t = d[j];
            j += 1;
            let v = match t {
                0 => {
                    let fim = d[j..].iter().position(|b| *b == 0).ok_or(ErroDeDados::Truncado("texto empilhado"))?;
                    let s = String::from_utf8_lossy(&d[j..j + fim]).into_owned();
                    j += fim + 1;
                    V::Simples(Valor::Texto(s))
                }
                1 => {
                    let b = u32_em(d, j)?;
                    j += 4;
                    V::Simples(Valor::Numero(f64::from(f32::from_le_bytes(b))))
                }
                2 => V::Simples(Valor::Nulo),
                3 => V::Simples(Valor::Indefinido),
                4 => {
                    j += 1;
                    V::Simples(Valor::Indefinido)
                }
                5 => {
                    let b = *d.get(j).ok_or(ErroDeDados::Truncado("booleano"))?;
                    j += 1;
                    V::Simples(Valor::Booleano(b != 0))
                }
                6 => {
                    let alto = u32_em(d, j)?;
                    let baixo = u32_em(d, j + 4)?;
                    j += 8;
                    let mut b = [0u8; 8];
                    b[..4].copy_from_slice(&baixo);
                    b[4..].copy_from_slice(&alto);
                    V::Simples(Valor::Numero(f64::from_le_bytes(b)))
                }
                7 => {
                    let b = u32_em(d, j)?;
                    j += 4;
                    V::Simples(Valor::Inteiro(i32::from_le_bytes(b)))
                }
                8 => {
                    let i = *d.get(j).ok_or(ErroDeDados::Truncado("constante"))?;
                    j += 1;
                    self.constante(u16::from(i))?
                }
                9 => {
                    let i = u16_em(d, j)?;
                    j += 2;
                    self.constante(i)?
                }
                _ => return Err(ErroDeDados::Truncado("tipo de valor empilhado desconhecido")),
            };
            self.pilha.push(v);
        }
        Ok(())
    }

    fn materializar(&self, v: &V, profundidade: usize) -> Valor {
        match v {
            V::Simples(s) => s.clone(),
            V::Ref(_) if profundidade > 64 => Valor::Indefinido,
            V::Ref(r) => match &self.caixas[*r] {
                Caixa::Objeto(m) => {
                    Valor::Objeto(m.iter().map(|(k, v)| (k.clone(), self.materializar(v, profundidade + 1))).collect())
                }
                Caixa::Lista(l) => Valor::Lista(l.iter().map(|v| self.materializar(v, profundidade + 1)).collect()),
            },
        }
    }

    /// As variáveis definidas até aqui, com objetos e listas já montados.
    pub fn variaveis(&self) -> BTreeMap<String, Valor> {
        let mut out: BTreeMap<String, Valor> =
            self.variaveis.iter().map(|(k, v)| (k.clone(), self.materializar(v, 0))).collect();
        if let Some(Caixa::Objeto(m)) = self.raiz.map(|r| &self.caixas[r]) {
            for (k, v) in m {
                out.entry(k.clone()).or_insert_with(|| self.materializar(v, 0));
            }
        }
        out
    }
}

fn numero(v: &Valor) -> f64 {
    match v {
        Valor::Inteiro(i) => f64::from(*i),
        Valor::Numero(n) => *n,
        Valor::Booleano(b) => f64::from(u8::from(*b)),
        Valor::Texto(s) => s.trim().parse().unwrap_or(f64::NAN),
        Valor::Nulo => 0.0,
        _ => f64::NAN,
    }
}

/// Executa todos os blocos de código de um arquivo e devolve as variáveis.
pub fn variaveis_do_arquivo(arquivo: &crate::swf::ArquivoSwf) -> Result<BTreeMap<String, Valor>, ErroDeDados> {
    let mut m = Maquina::new();
    for b in arquivo.blocos() {
        let b = b?;
        if b.tipo == crate::swf::BLOCO_CODIGO {
            m.executar(b.dados)?;
        }
    }
    Ok(m.variaveis())
}
