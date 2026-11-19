//! Mensagens que o cliente manda.
//!
//! As três primeiras linhas do login não têm prefixo (versão, conta, senha cifrada); por isso a leitura recebe a
//! fase em que a conversa está ([`FaseDoCliente`]). Depois disso, toda mensagem tem prefixo.

use crate::caminho::Caminho;
use crate::cifra::PREFIXO;
use crate::erro::ErroDeProtocolo;
use crate::ids::*;

/// Em que ponto da conversa o cliente está, para ler as linhas sem prefixo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaseDoCliente {
    /// Primeira linha no login: a versão.
    EsperandoVersao,
    /// Depois da versão: a conta e, em seguida, a senha cifrada (`#1...`).
    EsperandoConta,
    /// Tudo o mais.
    Normal,
}

/// Número da ação de movimento dentro de `GA`.
pub const ACAO_MOVIMENTO: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MensagemDoCliente {
    /// Versão do cliente, sem prefixo (ex.: `1.39.8`).
    Versao(String),
    /// Nome da conta, sem prefixo.
    Conta(String),
    /// Senha já cifrada com a chave do login (`#1...`).
    Senha(String),
    /// `Af`: pergunta pela fila de entrada.
    PedirFila,
    /// `Ax`: pede os servidores em que a conta tem personagem.
    PedirServidores,
    /// `AX<id>`: escolhe o servidor de jogo.
    EscolherServidor(IdServidor),
    /// `AT<bilhete>`: entrega o bilhete ao jogo.
    EntregarBilhete(Bilhete),
    /// `AV`: pede a versão regional.
    PedirVersaoRegional,
    /// `AL`: pede a lista de personagens.
    PedirPersonagens,
    /// `AA<nome>|<classe>|<sexo>|<cor1>|<cor2>|<cor3>`: cria personagem (cores em decimal, -1 = nenhuma).
    CriarPersonagem { nome: String, classe: IdClasse, sexo: Sexo, cores: [Cor; 3] },
    /// `AS<id>`: escolhe o personagem.
    EscolherPersonagem(IdPersonagem),
    /// `GC<tipo>`: cria o jogo (1 = jogo normal).
    CriarJogo(u8),
    /// `GI`: pede o conteúdo do mapa (quem está, objetos...).
    PedirConteudoDoMapa,
    /// `GA001<caminho>`: pede para andar.
    PedirMovimento(Caminho),
    /// `GKK<ação>`: a ação terminou no cliente (fim da animação de andar).
    AcaoTerminada(u32),
    /// `GKE<ação>|<célula>`: a ação foi interrompida na célula.
    AcaoInterrompida { acao: u32, celula: IdCelula },
    /// `ping`.
    Ping,
    /// Qualquer outra linha, guardada inteira.
    Desconhecida(String),
}

fn num<T: std::str::FromStr>(texto: &str, campo: &str, nome: &str) -> Result<T, ErroDeProtocolo> {
    campo.parse().map_err(|_| ErroDeProtocolo::malformada(texto, format!("{nome} não é número: {campo:?}")))
}

impl MensagemDoCliente {
    pub fn ler(t: &str, fase: FaseDoCliente) -> Result<Self, ErroDeProtocolo> {
        use MensagemDoCliente as M;
        match fase {
            FaseDoCliente::EsperandoVersao => return Ok(M::Versao(t.to_owned())),
            FaseDoCliente::EsperandoConta => {
                return Ok(if t.starts_with(PREFIXO) { M::Senha(t.to_owned()) } else { M::Conta(t.to_owned()) });
            }
            FaseDoCliente::Normal => {}
        }
        let m = if t == "Af" {
            M::PedirFila
        } else if t == "Ax" {
            M::PedirServidores
        } else if let Some(r) = t.strip_prefix("AX") {
            M::EscolherServidor(num(t, r, "servidor")?)
        } else if let Some(r) = t.strip_prefix("AT") {
            M::EntregarBilhete(Bilhete(r.to_owned()))
        } else if t == "AV" {
            M::PedirVersaoRegional
        } else if t == "AL" {
            M::PedirPersonagens
        } else if let Some(r) = t.strip_prefix("AA") {
            let c: Vec<&str> = r.split('|').collect();
            if c.len() != 6 {
                return Err(ErroDeProtocolo::malformada(t, "AA precisa de 6 campos"));
            }
            let cor = |s: &str| Cor::de_decimal(s).ok_or_else(|| ErroDeProtocolo::malformada(t, "cor inválida"));
            let sexo: u8 = num(t, c[2], "sexo")?;
            M::CriarPersonagem {
                nome: c[0].to_owned(),
                classe: num(t, c[1], "classe")?,
                sexo: Sexo::de_numero(sexo).ok_or_else(|| ErroDeProtocolo::malformada(t, "sexo fora de 0 e 1"))?,
                cores: [cor(c[3])?, cor(c[4])?, cor(c[5])?],
            }
        } else if let Some(r) = t.strip_prefix("AS") {
            M::EscolherPersonagem(num(t, r, "personagem")?)
        } else if let Some(r) = t.strip_prefix("GC") {
            M::CriarJogo(num(t, r, "tipo")?)
        } else if t == "GI" {
            M::PedirConteudoDoMapa
        } else if let Some(r) = t.strip_prefix("GA001") {
            M::PedirMovimento(Caminho::ler(r)?)
        } else if let Some(r) = t.strip_prefix("GKK") {
            M::AcaoTerminada(num(t, r, "ação")?)
        } else if let Some(r) = t.strip_prefix("GKE") {
            let (a, c) = r.split_once('|').ok_or_else(|| ErroDeProtocolo::malformada(t, "GKE sem célula"))?;
            M::AcaoInterrompida { acao: num(t, a, "ação")?, celula: num(t, c, "célula")? }
        } else if t == "ping" {
            M::Ping
        } else {
            M::Desconhecida(t.to_owned())
        };
        Ok(m)
    }

    /// A linha da mensagem (sem o `\n` e o byte zero; ver [`crate::quadro::quadro_do_cliente`]).
    pub fn escrever(&self) -> String {
        use MensagemDoCliente as M;
        match self {
            M::Versao(v) => v.clone(),
            M::Conta(c) => c.clone(),
            M::Senha(s) => s.clone(),
            M::PedirFila => "Af".to_owned(),
            M::PedirServidores => "Ax".to_owned(),
            M::EscolherServidor(s) => format!("AX{s}"),
            M::EntregarBilhete(b) => format!("AT{}", b.0),
            M::PedirVersaoRegional => "AV".to_owned(),
            M::PedirPersonagens => "AL".to_owned(),
            M::CriarPersonagem { nome, classe, sexo, cores } => format!(
                "AA{nome}|{classe}|{}|{}|{}|{}",
                sexo.numero(),
                cores[0].decimal(),
                cores[1].decimal(),
                cores[2].decimal()
            ),
            M::EscolherPersonagem(id) => format!("AS{id}"),
            M::CriarJogo(t) => format!("GC{t}"),
            M::PedirConteudoDoMapa => "GI".to_owned(),
            M::PedirMovimento(c) => format!("GA001{c}"),
            M::AcaoTerminada(a) => format!("GKK{a}"),
            M::AcaoInterrompida { acao, celula } => format!("GKE{acao}|{celula}"),
            M::Ping => "ping".to_owned(),
            M::Desconhecida(t) => t.clone(),
        }
    }
}
