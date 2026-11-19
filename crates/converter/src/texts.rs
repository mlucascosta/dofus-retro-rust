//! Texts the converter prints for the author, in Brazilian Portuguese (pt-BR), in one place.
//!
//! The converter is the author's tool, not part of the game; its texts live here so the logic stays free of them.
//! The game texts are in `retro_game::texts`.

pub const HELP: &str = "Uso:
  retro-converter lang <pasta com versions_*.txt e swf/> <saída>
  retro-converter maps <pasta data/maps> <scripts/data do servidor> <saída>
  retro-converter import-maps <pasta com mapas claros .txt> <saída>
  retro-converter docs <pasta do cliente> <saída>   (data/docs e data/tutorials -> JSON)
  retro-converter index <pasta do cliente> <saída> [língua, padrão pt]   (gera pacote.json)
  retro-converter completeness <saída>   (tabela por família, lida do pacote.json)
Os nomes antigos dos comandos (idioma, mapas, importar-mapas, documentos, indice, completude) continuam valendo.
A saída é a pasta de dados do jogo em Rust (variável DOFUS_RETRO_DADOS). Não a coloque no repositório.";

pub fn error(e: &dyn std::fmt::Display) -> String {
    format!("erro: {e}")
}

pub fn summary(converted: usize, missing: usize) -> String {
    format!("convertidos: {converted}; pendentes ou faltando: {missing}")
}

pub fn missing_item(f: &str) -> String {
    format!("  falta: {f}")
}

pub fn no_audio_lang(file: &str) -> String {
    format!("sem {file}: os sons ficam sem entrada até converter o idioma")
}

/// Column headers of the completeness table.
pub const TABLE_HEADER: [&str; 6] = ["família", "total", "convertidos", "falhas", "pendentes", "%"];
pub const TABLE_TOTAL: &str = "TOTAL";
