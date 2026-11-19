//! Tipos fortes para os identificadores que circulam no protocolo.

use std::fmt;
use std::str::FromStr;

macro_rules! numero {
    ($(#[$doc:meta])* $nome:ident, $tipo:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $nome(pub $tipo);

        impl fmt::Display for $nome {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $nome {
            type Err = std::num::ParseIntError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                s.trim().parse().map($nome)
            }
        }
    };
}

numero!(/// Número de um personagem.
    IdPersonagem, i64);
numero!(/// Número de um mapa.
    IdMapa, u32);
numero!(/// Índice de uma célula dentro do mapa (0 a 4095 cabe em dois símbolos).
    IdCelula, u16);
numero!(/// Número de um servidor de jogo, como o login o lista.
    IdServidor, u16);
numero!(/// Classe do personagem (1 a 12 no Dofus; o canteiro do autor usa até 20).
    IdClasse, u16);
numero!(/// Número da figura (aparência) de um personagem.
    IdFigura, u32);

/// Sexo do personagem; no protocolo, 0 ou 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sexo {
    Masculino,
    Feminino,
}

impl Sexo {
    pub fn numero(self) -> u8 {
        match self {
            Sexo::Masculino => 0,
            Sexo::Feminino => 1,
        }
    }

    pub fn de_numero(n: u8) -> Option<Self> {
        match n {
            0 => Some(Sexo::Masculino),
            1 => Some(Sexo::Feminino),
            _ => None,
        }
    }
}

/// Cor escolhida pelo jogador (0xRRGGBB) ou nenhuma (-1 no protocolo).
///
/// Atenção à base: no pedido de criação a cor vai em decimal; nas listas que o servidor manda, em hexadecimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Cor(pub Option<u32>);

impl Cor {
    pub const NENHUMA: Cor = Cor(None);

    pub fn decimal(&self) -> String {
        self.0.map_or_else(|| "-1".to_owned(), |c| c.to_string())
    }

    pub fn hexadecimal(&self) -> String {
        self.0.map_or_else(|| "-1".to_owned(), |c| format!("{c:x}"))
    }

    pub fn de_decimal(s: &str) -> Option<Cor> {
        if s == "-1" {
            return Some(Cor(None));
        }
        s.parse().ok().map(|c| Cor(Some(c)))
    }

    pub fn de_hexadecimal(s: &str) -> Option<Cor> {
        if s == "-1" {
            return Some(Cor(None));
        }
        u32::from_str_radix(s, 16).ok().map(|c| Cor(Some(c)))
    }
}

/// Bilhete que o login entrega para entrar no jogo.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bilhete(pub String);

/// Chave de decifração do arquivo de mapa (texto hexadecimal), que o jogo manda ao entrar no mapa.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChaveDeMapa(pub String);

/// Carimbo de data do arquivo de mapa (parte do nome do arquivo no cliente).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DataDoMapa(pub String);
