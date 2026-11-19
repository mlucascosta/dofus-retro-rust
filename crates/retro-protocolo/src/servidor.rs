//! Mensagens que o servidor (login ou jogo) manda ao cliente.
//!
//! O prefixo não tem tamanho fixo (`HC`, `AlK`, `GDM`...): a leitura tenta do mais específico para o mais geral.
//! O que não se conhece vira [`MensagemDoServidor::Desconhecida`], com o texto inteiro.

use crate::caminho::Caminho;
use crate::erro::ErroDeProtocolo;
use crate::ids::*;

/// Um servidor na lista de estados (`AH`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoDeServidor {
    pub id: IdServidor,
    /// 0 desligado, 1 ligado, 2 salvando (valores usados pelo emulador).
    pub estado: u8,
    pub completude: u32,
    pub pode_entrar: bool,
}

/// Um personagem na lista da conta (`ALK`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumoDePersonagem {
    pub id: IdPersonagem,
    pub nome: String,
    pub nivel: u32,
    pub figura: IdFigura,
    pub cores: [Cor; 3],
    /// Aparência do equipamento, como veio (lista separada por vírgulas).
    pub equipamento: String,
    pub vendedor: bool,
    pub servidor: IdServidor,
    /// Campos finais (morto e número de mortes no modo heroico), como vieram.
    pub resto: Vec<String>,
}

/// O personagem escolhido (`ASK`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonagemEscolhido {
    pub id: IdPersonagem,
    pub nome: String,
    pub nivel: u32,
    /// -1 quando o personagem está transformado.
    pub classe: i32,
    pub sexo: u8,
    pub figura: IdFigura,
    pub cores: [Cor; 3],
    /// Inventário, como veio (lista de objetos separados por `;`).
    pub inventario: String,
}

/// Motivo de recusa na criação (`AAE`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecusaDeCriacao {
    /// `a`: nome já existe.
    NomeExiste,
    /// `f`: a conta não tem mais vaga.
    ContaCheia,
    /// `F`: falha geral (nome inválido, classe recusada...).
    Falhou,
    Outro(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MensagemDoServidor {
    // ----- login -----
    /// `HC<chave>`: o login dá a chave da cifra da senha.
    ChaveDeLogin(String),
    /// `AlK<0|1>`: conta aceita (1 = moderador).
    ContaAceita { moderador: bool },
    /// `AlE<motivo><detalhe>`: conta recusada (f dados errados, v versão, b banida, d já conectada...).
    ContaRecusada { motivo: char, detalhe: String },
    /// `Ad<apelido>`.
    Apelido(String),
    /// `Ac<número>`: comunidade.
    Comunidade(i32),
    /// `AH<id;estado;completude;pode>|...`: estado dos servidores.
    EstadosDosServidores(Vec<EstadoDeServidor>),
    /// `AQ<pergunta>`: pergunta secreta.
    PerguntaSecreta(String),
    /// `Af<campos|...>`: posição na fila de entrada, como veio.
    Fila(Vec<String>),
    /// `AxK<assinatura>|<servidor,personagens>|...`: servidores em que a conta tem personagem.
    ServidoresDaConta { assinatura_ms: i64, servidores: Vec<(IdServidor, u32)> },
    /// `AYK<host>:<porta>;<bilhete>`: onde fica o jogo e o bilhete para entrar.
    EnderecoDoJogo { host: String, porta: u16, bilhete: Bilhete },
    /// `AXE<motivo>`: servidor recusado (d indisponível, f cheio, r sem permissão...).
    ServidorRecusado(String),

    // ----- jogo: entrada e personagens -----
    /// `HG`: o jogo cumprimenta ao conectar.
    BoasVindasDoJogo,
    /// `ATK<resto>`: bilhete aceito.
    BilheteAceito(String),
    /// `ATE`: bilhete recusado.
    BilheteRecusado,
    /// `AV<número>`: versão regional.
    VersaoRegional(String),
    /// `ALK<assinatura>|<quantidade>|<personagem>|...`.
    ListaDePersonagens { assinatura_ms: i64, personagens: Vec<ResumoDePersonagem> },
    /// `AAK`: personagem criado.
    CriacaoAceita,
    /// `AAE<motivo>`.
    CriacaoRecusada(RecusaDeCriacao),
    /// `ASK|...`.
    PersonagemEscolhido(PersonagemEscolhido),
    /// `ASE`: escolha recusada.
    EscolhaRecusada,

    // ----- jogo: mapa e movimento -----
    /// `GCK|<estado>|<nome>`: o jogo foi criado para o personagem.
    JogoCriado { estado: i32, nome: String },
    /// `GDM|<mapa>|<data>|<chave>`: entre neste mapa (abre o arquivo `<mapa>_<data>` e decifra com a chave).
    DadosDoMapa { mapa: IdMapa, data: DataDoMapa, chave: ChaveDeMapa },
    /// `GDK`: terminou de mandar o conteúdo do mapa.
    MapaCompleto,
    /// `GA<ação>;1;<ator>;<caminho>`: alguém anda.
    Movimento { acao: u32, ator: i64, caminho: Caminho },
    /// `GA;0`: o pedido de ação foi recusado.
    AcaoRecusada,
    /// Outras ações de jogo (`GA<ação>;<tipo>;<campos...>`), como vieram.
    AcaoDeJogo { acao: Option<u32>, tipo: i32, campos: Vec<String> },
    /// `GM|...`: entram ou saem atores do mapa; cada item como veio.
    AtoresDoMapa(Vec<String>),
    /// `BN`: nada (confirmação vazia).
    Nada,
    /// `Im<código>[;parâmetros]`: mensagem de informação pelo número do texto no idioma.
    Informacao(String),

    /// Qualquer outra coisa, guardada inteira.
    Desconhecida(String),
}

fn num<T: std::str::FromStr>(texto: &str, campo: &str, nome: &str) -> Result<T, ErroDeProtocolo> {
    campo.parse().map_err(|_| ErroDeProtocolo::malformada(texto, format!("{nome} não é número: {campo:?}")))
}

fn cores_hex(texto: &str, c: &[&str]) -> Result<[Cor; 3], ErroDeProtocolo> {
    let um = |s: &str| {
        Cor::de_hexadecimal(s).ok_or_else(|| ErroDeProtocolo::malformada(texto, format!("cor inválida: {s:?}")))
    };
    Ok([um(c[0])?, um(c[1])?, um(c[2])?])
}

impl MensagemDoServidor {
    pub fn ler(t: &str) -> Result<Self, ErroDeProtocolo> {
        use MensagemDoServidor as M;
        let m = if let Some(r) = t.strip_prefix("HC") {
            M::ChaveDeLogin(r.to_owned())
        } else if t == "HG" {
            M::BoasVindasDoJogo
        } else if let Some(r) = t.strip_prefix("AlK") {
            M::ContaAceita { moderador: r == "1" }
        } else if let Some(r) = t.strip_prefix("AlE") {
            let mut cs = r.chars();
            let motivo = cs.next().ok_or_else(|| ErroDeProtocolo::malformada(t, "sem motivo"))?;
            M::ContaRecusada { motivo, detalhe: cs.collect() }
        } else if let Some(r) = t.strip_prefix("AxK") {
            let mut partes = r.split('|');
            let assinatura_ms = num(t, partes.next().unwrap_or(""), "assinatura")?;
            let mut servidores = Vec::new();
            for p in partes.filter(|p| !p.is_empty()) {
                let (s, n) = p.split_once(',').ok_or_else(|| ErroDeProtocolo::malformada(t, "servidor sem vírgula"))?;
                servidores.push((num(t, s, "servidor")?, num(t, n, "quantidade")?));
            }
            M::ServidoresDaConta { assinatura_ms, servidores }
        } else if let Some(r) = t.strip_prefix("AYK") {
            let (end, bilhete) = r.split_once(';').ok_or_else(|| ErroDeProtocolo::malformada(t, "sem bilhete"))?;
            let (host, porta) =
                end.rsplit_once(':').ok_or_else(|| ErroDeProtocolo::malformada(t, "endereço sem porta"))?;
            M::EnderecoDoJogo {
                host: host.to_owned(),
                porta: num(t, porta, "porta")?,
                bilhete: Bilhete(bilhete.to_owned()),
            }
        } else if let Some(r) = t.strip_prefix("AXE") {
            M::ServidorRecusado(r.to_owned())
        } else if let Some(r) = t.strip_prefix("AH") {
            let mut v = Vec::new();
            for p in r.split('|').filter(|p| !p.is_empty()) {
                let c: Vec<&str> = p.split(';').collect();
                if c.len() < 4 {
                    return Err(ErroDeProtocolo::malformada(t, "servidor com menos de 4 campos"));
                }
                v.push(EstadoDeServidor {
                    id: num(t, c[0], "servidor")?,
                    estado: num(t, c[1], "estado")?,
                    completude: num(t, c[2], "completude")?,
                    pode_entrar: c[3] == "1",
                });
            }
            M::EstadosDosServidores(v)
        } else if let Some(r) = t.strip_prefix("Ad") {
            M::Apelido(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Ac") {
            M::Comunidade(num(t, r, "comunidade")?)
        } else if let Some(r) = t.strip_prefix("AQ") {
            M::PerguntaSecreta(r.to_owned())
        } else if let Some(r) = t.strip_prefix("Af") {
            M::Fila(r.split('|').map(str::to_owned).collect())
        } else if let Some(r) = t.strip_prefix("ATK") {
            M::BilheteAceito(r.to_owned())
        } else if t == "ATE" {
            M::BilheteRecusado
        } else if let Some(r) = t.strip_prefix("AV") {
            M::VersaoRegional(r.to_owned())
        } else if let Some(r) = t.strip_prefix("ALK") {
            ler_lista(t, r)?
        } else if t == "AAK" {
            M::CriacaoAceita
        } else if let Some(r) = t.strip_prefix("AAE") {
            M::CriacaoRecusada(match r {
                "a" => RecusaDeCriacao::NomeExiste,
                "f" => RecusaDeCriacao::ContaCheia,
                "F" => RecusaDeCriacao::Falhou,
                o => RecusaDeCriacao::Outro(o.to_owned()),
            })
        } else if let Some(r) = t.strip_prefix("ASK|") {
            ler_escolhido(t, r)?
        } else if t == "ASE" {
            M::EscolhaRecusada
        } else if let Some(r) = t.strip_prefix("GCK|") {
            let (e, nome) = r.split_once('|').ok_or_else(|| ErroDeProtocolo::malformada(t, "sem nome"))?;
            M::JogoCriado { estado: num(t, e, "estado")?, nome: nome.to_owned() }
        } else if let Some(r) = t.strip_prefix("GDM|") {
            let c: Vec<&str> = r.split('|').collect();
            if c.len() < 3 {
                return Err(ErroDeProtocolo::malformada(t, "GDM precisa de mapa, data e chave"));
            }
            M::DadosDoMapa {
                mapa: num(t, c[0], "mapa")?,
                data: DataDoMapa(c[1].to_owned()),
                chave: ChaveDeMapa(c[2].to_owned()),
            }
        } else if t == "GDK" {
            M::MapaCompleto
        } else if let Some(r) = t.strip_prefix("GA") {
            ler_acao(t, r)?
        } else if let Some(r) = t.strip_prefix("GM|") {
            M::AtoresDoMapa(r.split('|').map(str::to_owned).collect())
        } else if t == "BN" {
            M::Nada
        } else if let Some(r) = t.strip_prefix("Im") {
            M::Informacao(r.to_owned())
        } else {
            M::Desconhecida(t.to_owned())
        };
        Ok(m)
    }

    /// Lê e, se o conteúdo vier malformado, devolve como desconhecida (nunca falha).
    pub fn ler_ou_cru(t: &str) -> Self {
        Self::ler(t).unwrap_or_else(|_| MensagemDoServidor::Desconhecida(t.to_owned()))
    }

    pub fn escrever(&self) -> String {
        use MensagemDoServidor as M;
        match self {
            M::ChaveDeLogin(k) => format!("HC{k}"),
            M::ContaAceita { moderador } => format!("AlK{}", u8::from(*moderador)),
            M::ContaRecusada { motivo, detalhe } => format!("AlE{motivo}{detalhe}"),
            M::Apelido(a) => format!("Ad{a}"),
            M::Comunidade(c) => format!("Ac{c}"),
            M::EstadosDosServidores(v) => {
                let itens: Vec<String> = v
                    .iter()
                    .map(|s| format!("{};{};{};{}", s.id, s.estado, s.completude, u8::from(s.pode_entrar)))
                    .collect();
                format!("AH{}", itens.join("|"))
            }
            M::PerguntaSecreta(p) => format!("AQ{p}"),
            M::Fila(c) => format!("Af{}", c.join("|")),
            M::ServidoresDaConta { assinatura_ms, servidores } => {
                let mut s = format!("AxK{assinatura_ms}");
                for (id, n) in servidores {
                    s.push_str(&format!("|{id},{n}"));
                }
                s
            }
            M::EnderecoDoJogo { host, porta, bilhete } => format!("AYK{host}:{porta};{}", bilhete.0),
            M::ServidorRecusado(m) => format!("AXE{m}"),
            M::BoasVindasDoJogo => "HG".to_owned(),
            M::BilheteAceito(r) => format!("ATK{r}"),
            M::BilheteRecusado => "ATE".to_owned(),
            M::VersaoRegional(v) => format!("AV{v}"),
            M::ListaDePersonagens { assinatura_ms, personagens } => {
                let mut s = format!("ALK{assinatura_ms}|{}", personagens.len());
                for p in personagens {
                    s.push_str(&format!(
                        "|{};{};{};{};{};{};{};{};{};{}",
                        p.id,
                        p.nome,
                        p.nivel,
                        p.figura,
                        p.cores[0].hexadecimal(),
                        p.cores[1].hexadecimal(),
                        p.cores[2].hexadecimal(),
                        p.equipamento,
                        u8::from(p.vendedor),
                        p.servidor
                    ));
                    for r in &p.resto {
                        s.push(';');
                        s.push_str(r);
                    }
                }
                s
            }
            M::CriacaoAceita => "AAK".to_owned(),
            M::CriacaoRecusada(r) => format!(
                "AAE{}",
                match r {
                    RecusaDeCriacao::NomeExiste => "a",
                    RecusaDeCriacao::ContaCheia => "f",
                    RecusaDeCriacao::Falhou => "F",
                    RecusaDeCriacao::Outro(o) => o,
                }
            ),
            M::PersonagemEscolhido(p) => format!(
                "ASK|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                p.id,
                p.nome,
                p.nivel,
                p.classe,
                p.sexo,
                p.figura,
                p.cores[0].hexadecimal(),
                p.cores[1].hexadecimal(),
                p.cores[2].hexadecimal(),
                p.inventario
            ),
            M::EscolhaRecusada => "ASE".to_owned(),
            M::JogoCriado { estado, nome } => format!("GCK|{estado}|{nome}"),
            M::DadosDoMapa { mapa, data, chave } => format!("GDM|{mapa}|{}|{}", data.0, chave.0),
            M::MapaCompleto => "GDK".to_owned(),
            M::Movimento { acao, ator, caminho } => format!("GA{acao};1;{ator};{caminho}"),
            M::AcaoRecusada => "GA;0".to_owned(),
            M::AcaoDeJogo { acao, tipo, campos } => {
                let mut s = format!("GA{};{tipo}", acao.map(|a| a.to_string()).unwrap_or_default());
                for c in campos {
                    s.push(';');
                    s.push_str(c);
                }
                s
            }
            M::AtoresDoMapa(v) => format!("GM|{}", v.join("|")),
            M::Nada => "BN".to_owned(),
            M::Informacao(i) => format!("Im{i}"),
            M::Desconhecida(t) => t.clone(),
        }
    }
}

fn ler_lista(t: &str, r: &str) -> Result<MensagemDoServidor, ErroDeProtocolo> {
    let mut partes = r.split('|');
    let assinatura_ms = num(t, partes.next().unwrap_or(""), "assinatura")?;
    let quantos: usize = num(t, partes.next().unwrap_or(""), "quantidade")?;
    let mut personagens = Vec::new();
    for p in partes.filter(|p| !p.is_empty()) {
        let c: Vec<&str> = p.split(';').collect();
        if c.len() < 10 {
            return Err(ErroDeProtocolo::malformada(t, "personagem com menos de 10 campos"));
        }
        personagens.push(ResumoDePersonagem {
            id: num(t, c[0], "id")?,
            nome: c[1].to_owned(),
            nivel: num(t, c[2], "nível")?,
            figura: num(t, c[3], "figura")?,
            cores: cores_hex(t, &c[4..7])?,
            equipamento: c[7].to_owned(),
            vendedor: c[8] == "1",
            servidor: num(t, c[9], "servidor")?,
            resto: c[10..].iter().map(|s| (*s).to_owned()).collect(),
        });
    }
    if personagens.len() != quantos {
        return Err(ErroDeProtocolo::malformada(t, "a quantidade não bate com a lista"));
    }
    Ok(MensagemDoServidor::ListaDePersonagens { assinatura_ms, personagens })
}

fn ler_escolhido(t: &str, r: &str) -> Result<MensagemDoServidor, ErroDeProtocolo> {
    let c: Vec<&str> = r.splitn(10, '|').collect();
    if c.len() < 9 {
        return Err(ErroDeProtocolo::malformada(t, "ASK com menos de 9 campos"));
    }
    Ok(MensagemDoServidor::PersonagemEscolhido(PersonagemEscolhido {
        id: num(t, c[0], "id")?,
        nome: c[1].to_owned(),
        nivel: num(t, c[2], "nível")?,
        classe: num(t, c[3], "classe")?,
        sexo: num(t, c[4], "sexo")?,
        figura: num(t, c[5], "figura")?,
        cores: cores_hex(t, &c[6..9])?,
        inventario: c.get(9).map(|s| (*s).to_owned()).unwrap_or_default(),
    }))
}

fn ler_acao(t: &str, r: &str) -> Result<MensagemDoServidor, ErroDeProtocolo> {
    // r = "<ação opcional>;<tipo>;<campos...>"
    let mut c = r.split(';');
    let acao_txt = c.next().unwrap_or("");
    let acao = if acao_txt.is_empty() {
        None
    } else {
        match acao_txt.parse::<u32>() {
            Ok(a) => Some(a),
            // GAS, GAF e outras de luta: ainda não tipadas
            Err(_) => return Ok(MensagemDoServidor::Desconhecida(t.to_owned())),
        }
    };
    let tipo: i32 = match c.next() {
        Some(x) => num(t, x, "tipo")?,
        None => return Ok(MensagemDoServidor::Desconhecida(t.to_owned())),
    };
    let campos: Vec<String> = c.map(str::to_owned).collect();
    if acao.is_none() && tipo == 0 && campos.is_empty() {
        return Ok(MensagemDoServidor::AcaoRecusada);
    }
    if let (Some(acao), 1, [ator, caminho]) = (acao, tipo, campos.as_slice()) {
        return Ok(MensagemDoServidor::Movimento {
            acao,
            ator: num(t, ator, "ator")?,
            caminho: Caminho::ler(caminho)?,
        });
    }
    Ok(MensagemDoServidor::AcaoDeJogo { acao, tipo, campos })
}
