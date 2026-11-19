//! Efeitos (feitiços, auras, cinemáticas): `efeito.json` ao lado da folha, com o tipo de comportamento lido do código
//! do arquivo original. Especificação: `ESPECIFICACOES/09-efeitos.md`.

use crate::erro::ErroDeDados;
use serde_json::Value;

pub const FORMATO: &str = "efeito-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comportamento {
    /// Só quadros, sons e fim: a folha basta.
    LinhaDoTempo,
    /// Usa origem, destino, ângulo ou nível dados pelo jogo: a folha basta, o motor posiciona e gira.
    Orientado,
    /// Cria clipes, sorteia números ou roda código a cada quadro: precisa de executor próprio no motor.
    Particulas,
}

/// O que o efeito recebe do jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entrada {
    Origem,
    Destino,
    Angulo,
    AnguloCalculado,
    Nivel,
    Rotacao,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Efeito {
    pub comportamento: Comportamento,
    pub entradas: Vec<Entrada>,
    /// Pistas lidas do código (`onEnterFrame`, `attachMovie`, `aleatorio`, `duplica_clipe`, `relogio`, `Math`...).
    pub sinais: Vec<String>,
    /// Nomes de animações da mesma folha que o código cria em tempo de execução.
    pub clipes_criados: Vec<String>,
    pub precisa_do_motor: bool,
    pub duracao_quadros: u32,
}

impl Efeito {
    pub fn ler(texto: &str) -> Result<Self, ErroDeDados> {
        let v: Value = serde_json::from_str(texto).map_err(|e| ErroDeDados::Formato(format!("efeito: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMATO) {
            return Err(ErroDeDados::Formato(format!("efeito: falta formato {FORMATO}")));
        }
        let lista = |c: &str| -> Vec<String> {
            v.get(c)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let comportamento = match v.get("tipo").and_then(Value::as_str) {
            Some("linha_do_tempo") => Comportamento::LinhaDoTempo,
            Some("orientado") => Comportamento::Orientado,
            Some("particulas") => Comportamento::Particulas,
            t => return Err(ErroDeDados::Formato(format!("efeito: tipo {t:?}"))),
        };
        let entradas = lista("entradas")
            .iter()
            .map(|e| match e.as_str() {
                "origem" => Ok(Entrada::Origem),
                "destino" => Ok(Entrada::Destino),
                "angulo" => Ok(Entrada::Angulo),
                "angulo_calculado" => Ok(Entrada::AnguloCalculado),
                "nivel" => Ok(Entrada::Nivel),
                "rotacao" => Ok(Entrada::Rotacao),
                o => Err(ErroDeDados::Formato(format!("efeito: entrada {o:?}"))),
            })
            .collect::<Result<_, _>>()?;
        let precisa_do_motor =
            v.get("precisa_do_motor").and_then(Value::as_bool).unwrap_or(comportamento != Comportamento::LinhaDoTempo);
        Ok(Efeito {
            comportamento,
            entradas,
            sinais: lista("sinais"),
            clipes_criados: lista("clipes_criados"),
            precisa_do_motor,
            duracao_quadros: v
                .get("duracao_quadros")
                .and_then(Value::as_u64)
                .map_or(1, |n| n.min(u64::from(u32::MAX)) as u32),
        })
    }
}
