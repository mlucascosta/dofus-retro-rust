//! Leitura dos arquivos de dados do cliente Dofus Retro 1.39.8, escrita a partir de
//! `ESPECIFICACOES/02-idioma.md` e `ESPECIFICACOES/03-mapa.md`.
//!
//! - [`swf`]: abre o contêiner Flash (com ou sem compressão) e percorre os blocos; [`swf::escrita`] monta arquivos
//!   sintéticos (usado pelos testes e por ferramentas).
//! - [`avm1`]: executa o código simples dos arquivos de dados (só empilhar valores e gravar variáveis).
//! - [`valor`]: os valores que saem dessa execução.
//! - [`idioma`]: arquivos de idioma e a lista de versões.
//! - [`mapa`]: arquivo de mapa, decifração do `mapData` e células.

pub mod avm1;
pub mod erro;
pub mod idioma;
pub mod mapa;
pub mod swf;
pub mod valor;

pub use erro::ErroDeDados;
pub use valor::Valor;
