//! Cifra da senha. O login manda uma chave (`HC` + chave); o cliente responde a senha cifrada com ela.
//!
//! Para cada caractere da senha, na posição i, com código c e k = código do caractere i da chave:
//! saem dois símbolos do alfabeto, o de índice (c / 16 + k) mod 64 e o de índice (c mod 16 + k) mod 64.
//! O resultado leva o prefixo `#1`.

use crate::caminho::{indice_no_alfabeto, ALFABETO};
use crate::erro::ErroDeProtocolo;

/// Prefixo da senha cifrada.
pub const PREFIXO: &str = "#1";

pub fn cifrar_senha(senha: &str, chave: &str) -> Result<String, ErroDeProtocolo> {
    let chave: Vec<u32> = chave.chars().map(u32::from).collect();
    let n = senha.chars().count();
    if chave.len() < n {
        return Err(ErroDeProtocolo::ChaveCurta { senha: n, chave: chave.len() });
    }
    let mut out = String::with_capacity(2 + 2 * n);
    out.push_str(PREFIXO);
    for (c, k) in senha.chars().map(u32::from).zip(&chave) {
        out.push(ALFABETO[((c / 16 + k) % 64) as usize] as char);
        out.push(ALFABETO[((c % 16 + k) % 64) as usize] as char);
    }
    Ok(out)
}

/// O caminho inverso, para o lado do servidor (e para testes). Só é exato para caracteres de código abaixo de 1024.
pub fn decifrar_senha(cifrada: &str, chave: &str) -> Result<String, ErroDeProtocolo> {
    let corpo = cifrada
        .strip_prefix(PREFIXO)
        .ok_or_else(|| ErroDeProtocolo::malformada(cifrada, "senha cifrada sem o prefixo #1"))?;
    let simbolos: Vec<char> = corpo.chars().collect();
    if simbolos.len() % 2 != 0 {
        return Err(ErroDeProtocolo::malformada(cifrada, "número ímpar de símbolos"));
    }
    let chave: Vec<u32> = chave.chars().map(u32::from).collect();
    if chave.len() < simbolos.len() / 2 {
        return Err(ErroDeProtocolo::ChaveCurta { senha: simbolos.len() / 2, chave: chave.len() });
    }
    let mut out = String::new();
    for (par, k) in simbolos.chunks(2).zip(&chave) {
        let a = indice_no_alfabeto(par[0]).ok_or(ErroDeProtocolo::ForaDoAlfabeto(par[0]))? as u32;
        let b = indice_no_alfabeto(par[1]).ok_or(ErroDeProtocolo::ForaDoAlfabeto(par[1]))? as u32;
        let alto = (a + 64 * 16 - k % 64) % 64;
        let baixo = (b + 64 * 16 - k % 64) % 64;
        if baixo >= 16 {
            return Err(ErroDeProtocolo::malformada(cifrada, "par que não veio desta chave"));
        }
        let c = alto * 16 + baixo;
        out.push(
            char::from_u32(c).ok_or_else(|| ErroDeProtocolo::malformada(cifrada, "código de caractere inválido"))?,
        );
    }
    Ok(out)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn exemplo_calculado_a_mao() {
        // 'A' = 65: 65/16 = 4, 65%16 = 1; chave 'a' = 97 → (4+97)%64 = 37 → 'L'; (1+97)%64 = 34 → 'I'
        assert_eq!(cifrar_senha("A", "a").unwrap(), "#1LI");
    }

    #[test]
    fn ida_e_volta() {
        let chave = "kqjxzwbvnmplrtsdgfhcueyoaiKQJXZW";
        for senha in ["tester", "test", "Senha-Com_Simbolos!9", "ção"] {
            let c = cifrar_senha(senha, chave).unwrap();
            assert_eq!(decifrar_senha(&c, chave).unwrap(), senha);
        }
    }

    #[test]
    fn chave_curta() {
        assert!(matches!(cifrar_senha("comprida", "abc"), Err(ErroDeProtocolo::ChaveCurta { .. })));
    }
}
