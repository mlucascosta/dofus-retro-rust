//! What the login says to a player or to a moderator, in Brazilian Portuguese. Only the `BA` console speaks plain text.

pub const AUTHORIZED: &str = "O endereço {0} foi autorizado.";
pub const UNAUTHORIZED: &str = "O endereço {0} deixou de ser autorizado.";
pub const NOT_AUTHORIZED: &str = "O endereço {0} não estava na lista.";
pub const LIST_HEADER: &str = "Endereços autorizados:";
pub const LIST_EMPTY: &str = "A lista de endereços autorizados está vazia.";
pub const CLEARED: &str = "{0} endereço(s) removido(s) da lista.";
pub const SERVER_STATE_SET: &str = "O servidor {0} passou ao estado {1}.";
pub const SERVER_STATE_SYNTAX: &str = "Uso: SERVERSTATE [SERVIDOR] [ESTADO]";
pub const SERVER_UNKNOWN: &str = "Servidor desconhecido. Servidores:";
pub const SERVER_LINE: &str = "- {0}";
pub const SYNTAX_ADDRESS: &str = "Uso: {0} [ENDEREÇO]";

/// Puts two values in the `{0}` and `{1}` places of a text.
pub fn fill2(text: &str, first: &str, second: &str) -> String {
    text.replace("{0}", first).replace("{1}", second)
}

/// Puts the values in the `{0}` places of a text.
pub fn fill(text: &str, value: &str) -> String {
    text.replace("{0}", value)
}
