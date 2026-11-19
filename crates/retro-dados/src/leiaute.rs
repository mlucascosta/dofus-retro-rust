//! Leiaute de tela (`leiaute-1`): o molde de cada tela da interface do programa original, como dado — nome, posição,
//! tamanho e tipo de cada componente. Especificação: `ESPECIFICACOES/10-interface-e-leiautes.md`.

use crate::erro::ErroDeDados;
use serde_json::Value;

pub const FORMATO: &str = "leiaute-1";

#[derive(Debug, Clone, PartialEq)]
pub struct Componente {
    /// Nome da instância (como o programa a chama), se tiver.
    pub nome: Option<String>,
    pub profundidade: u32,
    /// Tipo: nome exportado do símbolo (ex.: um componente de botão) ou `clipe`, `forma`, `texto`, `texto_editavel`.
    pub tipo: String,
    /// Posição da origem do componente, em pixels da tela.
    pub x: f64,
    pub y: f64,
    pub largura: f64,
    pub altura: f64,
    /// Caixa ocupada na tela (x0, y0, x1, y1), se o componente tem desenho.
    pub caixa: Option<[f64; 4]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leiaute {
    pub tela: String,
    pub componentes: Vec<Componente>,
}

impl Leiaute {
    pub fn ler(texto: &str) -> Result<Self, ErroDeDados> {
        let v: Value = serde_json::from_str(texto).map_err(|e| ErroDeDados::Formato(format!("leiaute: {e}")))?;
        if v.get("formato").and_then(Value::as_str) != Some(FORMATO) {
            return Err(ErroDeDados::Formato(format!("leiaute: falta formato {FORMATO}")));
        }
        let num = |o: &Value, c: &str| o.get(c).and_then(Value::as_f64).unwrap_or(0.0);
        let mut componentes = Vec::new();
        for c in v.get("componentes").and_then(Value::as_array).ok_or(ErroDeDados::CampoAusente("componentes"))? {
            let caixa = c.get("caixa").and_then(Value::as_array).and_then(|l| {
                let n: Vec<f64> = l.iter().filter_map(Value::as_f64).collect();
                (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
            });
            componentes.push(Componente {
                nome: c.get("nome").and_then(Value::as_str).map(str::to_owned),
                profundidade: c.get("profundidade").and_then(Value::as_u64).map_or(0, |n| n as u32),
                tipo: c.get("tipo").and_then(Value::as_str).unwrap_or("forma").to_owned(),
                x: num(c, "x"),
                y: num(c, "y"),
                largura: num(c, "largura"),
                altura: num(c, "altura"),
                caixa,
            });
        }
        Ok(Leiaute { tela: v.get("tela").and_then(Value::as_str).unwrap_or_default().to_owned(), componentes })
    }

    pub fn componente(&self, nome: &str) -> Option<&Componente> {
        self.componentes.iter().find(|c| c.nome.as_deref() == Some(nome))
    }
}
