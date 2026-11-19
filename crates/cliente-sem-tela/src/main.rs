//! cliente-sem-tela: prova pela rede que dá para entrar e chegar ao primeiro mapa.
//! Sai com 0 se todos os passos passaram e com 1 na primeira falha (2 para argumento inválido).

use cliente_sem_tela::{provar, Opcoes};
use retro_protocolo::ids::{IdClasse, IdServidor, Sexo};
use std::process::ExitCode;
use std::time::Duration;

const AJUDA: &str = "Uso: cliente-sem-tela [opções]
  --login HOST:PORTA     login (padrão 127.0.0.1:450)
  --conta NOME           conta (padrão tester)
  --senha SENHA          senha (padrão tester)
  --nome NOME            personagem a usar ou criar (padrão Provador)
  --classe N             classe na criação (padrão 8)
  --sexo 0|1             sexo na criação (padrão 0)
  --servidor N           servidor de jogo (padrão 601)
  --versao V             versão anunciada (padrão 1.39.8)
  --cliente PASTA        pasta do cliente: confere e decifra o arquivo do mapa
  --tempo SEGUNDOS       tempo limite de cada espera (padrão 30)
  --espera SEGUNDOS      espera entre tentativas e antes do jogo (padrão 2)
  --host-do-login        usa o host do login também para o jogo";

fn ler_opcoes() -> Result<Opcoes, String> {
    let mut o = Opcoes::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut valor = || args.next().ok_or_else(|| format!("{a} precisa de valor"));
        match a.as_str() {
            "--login" => o.login = valor()?,
            "--conta" => o.conta = valor()?,
            "--senha" => o.senha = valor()?,
            "--nome" => o.nome = valor()?,
            "--classe" => o.classe = IdClasse(valor()?.parse().map_err(|_| "classe inválida")?),
            "--sexo" => {
                o.sexo = Sexo::de_numero(valor()?.parse().map_err(|_| "sexo inválido")?).ok_or("sexo é 0 ou 1")?
            }
            "--servidor" => o.servidor = IdServidor(valor()?.parse().map_err(|_| "servidor inválido")?),
            "--versao" => o.versao = valor()?,
            "--cliente" => o.pasta_do_cliente = Some(valor()?.into()),
            "--tempo" => o.tempo_limite = Duration::from_secs_f64(valor()?.parse().map_err(|_| "tempo inválido")?),
            "--espera" => {
                let s = Duration::from_secs_f64(valor()?.parse().map_err(|_| "espera inválida")?);
                o.espera_entre_tentativas = s;
                o.espera_antes_do_jogo = s;
            }
            "--host-do-login" => o.usar_host_do_login = true,
            "-h" | "--help" | "--ajuda" => return Err(String::new()),
            outro => return Err(format!("opção desconhecida: {outro}")),
        }
    }
    Ok(o)
}

fn main() -> ExitCode {
    let o = match ler_opcoes() {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{AJUDA}");
            return ExitCode::from(2);
        }
    };
    let mut saida = std::io::stdout();
    match provar(&o, &mut saida) {
        Ok(r) => {
            println!("PROVA: {} passos, todos passaram", r.passos.len());
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("  FALHOU  {e}");
            ExitCode::from(1)
        }
    }
}
