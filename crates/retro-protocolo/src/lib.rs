//! Protocolo de rede do Dofus Retro 1.39.8, escrito a partir de `ESPECIFICACOES/01-protocolo.md`.
//!
//! - [`quadro`]: corta o fluxo de bytes em pacotes, nos dois sentidos, aos pedaços e sem quebrar UTF-8.
//! - [`cifra`]: a cifra da senha com a chave que o login manda.
//! - [`ids`]: tipos fortes para identificadores (mapa, célula, personagem, servidor, classe, cor...).
//! - [`caminho`]: codificação de células e direções usada no movimento.
//! - [`servidor`] e [`cliente`]: mensagens tipadas, com leitura e escrita; o que não se conhece fica como texto cru.

pub mod caminho;
pub mod cifra;
pub mod cliente;
pub mod erro;
pub mod ids;
pub mod quadro;
pub mod servidor;

pub use cliente::{FaseDoCliente, MensagemDoCliente};
pub use erro::ErroDeProtocolo;
pub use quadro::{LeitorDeQuadros, Sentido};
pub use servidor::MensagemDoServidor;

/// Versão do cliente que o login espera.
pub const VERSAO_DO_CLIENTE: &str = "1.39.8";
