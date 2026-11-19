//! Enquadramento: onde termina cada pacote.
//!
//! Servidor → cliente: cada pacote termina com o byte zero.
//! Cliente → servidor: cada pacote termina com o byte zero e pode levar várias linhas separadas por `\n`
//! (a última linha também termina com `\n`). Cada linha é uma mensagem.

use crate::erro::ErroDeProtocolo;
use std::collections::VecDeque;

/// Quem escreveu os bytes que estão sendo lidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sentido {
    /// Bytes que o servidor (login ou jogo) manda.
    DoServidor,
    /// Bytes que o cliente manda.
    DoCliente,
}

/// Limite padrão de um pacote sem terminar (1 MiB).
pub const LIMITE_PADRAO: usize = 1 << 20;

/// Leitor incremental: recebe bytes em pedaços quaisquer e devolve mensagens inteiras.
///
/// Um caractere de vários bytes partido entre duas leituras não estraga nada, porque o texto só é montado
/// quando o pacote inteiro chegou. Bytes que não formam UTF-8 válido viram o caractere de substituição.
#[derive(Debug)]
pub struct LeitorDeQuadros {
    sentido: Sentido,
    pendente: Vec<u8>,
    prontas: VecDeque<String>,
    limite: usize,
}

impl LeitorDeQuadros {
    pub fn new(sentido: Sentido) -> Self {
        Self::com_limite(sentido, LIMITE_PADRAO)
    }

    pub fn com_limite(sentido: Sentido, limite: usize) -> Self {
        LeitorDeQuadros { sentido, pendente: Vec::new(), prontas: VecDeque::new(), limite }
    }

    /// Junta bytes recebidos. Falha se um pacote passar do limite sem terminar (o que já estava pendente é descartado).
    pub fn alimentar(&mut self, bytes: &[u8]) -> Result<(), ErroDeProtocolo> {
        for parte in bytes.split_inclusive(|b| *b == 0) {
            if let Some((&0, corpo)) = parte.split_last() {
                self.pendente.extend_from_slice(corpo);
                let pacote = std::mem::take(&mut self.pendente);
                self.guardar(&pacote);
            } else {
                self.pendente.extend_from_slice(parte);
                if self.pendente.len() > self.limite {
                    self.pendente.clear();
                    return Err(ErroDeProtocolo::QuadroGrandeDemais { limite: self.limite });
                }
            }
        }
        Ok(())
    }

    fn guardar(&mut self, pacote: &[u8]) {
        let texto = String::from_utf8_lossy(pacote);
        match self.sentido {
            Sentido::DoServidor => {
                if !texto.is_empty() {
                    self.prontas.push_back(texto.into_owned());
                }
            }
            Sentido::DoCliente => {
                for linha in texto.split('\n') {
                    let linha = linha.strip_suffix('\r').unwrap_or(linha);
                    if !linha.is_empty() {
                        self.prontas.push_back(linha.to_owned());
                    }
                }
            }
        }
    }

    /// A próxima mensagem inteira, se houver.
    pub fn proxima(&mut self) -> Option<String> {
        self.prontas.pop_front()
    }

    /// Quantos bytes de um pacote ainda sem fim estão guardados.
    pub fn bytes_pendentes(&self) -> usize {
        self.pendente.len()
    }
}

/// Bytes de um pacote que o servidor manda.
pub fn quadro_do_servidor(texto: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(texto.len() + 1);
    v.extend_from_slice(texto.as_bytes());
    v.push(0);
    v
}

/// Bytes de um pacote do cliente com uma ou mais linhas.
pub fn quadro_do_cliente<S: AsRef<str>>(linhas: &[S]) -> Vec<u8> {
    let mut v = Vec::new();
    for l in linhas {
        v.extend_from_slice(l.as_ref().as_bytes());
        v.push(b'\n');
    }
    v.push(0);
    v
}
