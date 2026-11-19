//! retro-conversor: converte SWF de dados para os formatos de destino, numa pasta fora do repositório.
use std::path::PathBuf;
use std::process::ExitCode;

const AJUDA: &str = "Uso:
  retro-conversor idioma <pasta com versions_*.txt e swf/> <saída>
  retro-conversor mapas <pasta data/maps> <scripts/data do servidor> <saída>
  retro-conversor importar-mapas <pasta com mapas claros .txt> <saída>
  retro-conversor documentos <pasta do cliente> <saída>   (data/docs e data/tutorials -> JSON)
  retro-conversor indice <pasta do cliente> <saída> [língua, padrão pt]   (gera pacote.json)
  retro-conversor completude <saída>   (tabela por família, lida do pacote.json)
A saída é a pasta de dados do jogo em Rust (variável DOFUS_RETRO_DADOS). Não a coloque no repositório.";

fn main() -> ExitCode {
    let a: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let cmd = a.first().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let r = match (cmd.as_str(), a.len()) {
        ("idioma", 3) => conversor::converter_idioma(&a[1], &a[2]),
        ("mapas", 4) => conversor::converter_mapas(&a[1], &a[2], &a[3]),
        ("importar-mapas", 3) => conversor::importar_mapas_claros(&a[1], &a[2]),
        ("documentos", 3) => conversor::converter_documentos(&a[1], &a[2]),
        ("completude", 2) => {
            return match conversor::tabela_de_completude(&a[1]) {
                Ok(t) => {
                    print!("{t}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("erro: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ("indice", 3) => conversor::gerar_indice(&a[1], &a[2], "pt"),
        ("indice", 4) => conversor::gerar_indice(&a[1], &a[2], &a[3].to_string_lossy()),
        _ => {
            eprintln!("{AJUDA}");
            return ExitCode::from(2);
        }
    };
    match r {
        Ok(r) => {
            println!("convertidos: {}; pendentes ou faltando: {}", r.convertidos, r.faltaram.len());
            for f in r.faltaram.iter().take(20) {
                println!("  falta: {f}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::from(1)
        }
    }
}
