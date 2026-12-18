//! What the login says to a player or to a moderator, in Brazilian Portuguese. Only the `BA` console speaks plain text.

pub const AUTHORIZED: &str = "O endereço {0} foi autorizado.";
pub const UNAUTHORIZED: &str = "O endereço {0} deixou de ser autorizado.";
pub const NOT_AUTHORIZED: &str = "O endereço {0} não estava na lista.";
pub const LIST_HEADER: &str = "Endereços autorizados:";
pub const LIST_EMPTY: &str = "A lista de endereços autorizados está vazia.";
pub const CLEARED: &str = "{0} endereço(s) removido(s) da lista.";
pub const SYNTAX_ADDRESS: &str = "Uso: {0} [ENDEREÇO]";

/// Puts the values in the `{0}` places of a text.
pub fn fill(text: &str, value: &str) -> String {
    text.replace("{0}", value)
}
