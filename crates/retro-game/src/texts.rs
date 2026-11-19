//! Every text shown on screen or printed for the player, in Brazilian Portuguese (pt-BR), in one place.
//!
//! The game logic never writes player-facing text inline: it uses the constants and functions below. The game data
//! (names of maps, items, spells...) comes from the `pt` lang of the data pack, not from here. A future translation
//! means replacing this table, without touching the logic.

use retro_protocol::server::CreationRefusal;

// ------------------------------------------------------------ login screen and notices

/// Title of the login screen and label of its button.
pub const LOGIN_TITLE: &str = "Entrar";
pub const ENTER_BUTTON: &str = "Entrar";
pub const PLAY_BUTTON: &str = "Jogar";
pub const CREATE_BUTTON: &str = "Criar";
pub const ACCOUNT_LABEL: &str = "Conta";
pub const PASSWORD_LABEL: &str = "Senha";
pub const NAME_LABEL: &str = "Nome";

pub const SERVERS_TITLE: &str = "Escolha o servidor";
pub const CHARACTERS_TITLE: &str = "Seus personagens";
pub const CREATION_TITLE: &str = "Novo personagem";

pub const TYPE_ACCOUNT_AND_PASSWORD: &str = "Escreva a conta e a senha.";
pub const CONNECTING: &str = "Conectando...";
pub const CREATE_A_CHARACTER: &str = "Crie um personagem.";
pub const TYPE_A_NAME: &str = "Escreva um nome.";
pub const WRONG_CREDENTIALS: &str = "Conta ou senha erradas.";
pub const VERSION_REFUSED: &str = "Versão recusada pelo servidor.";
pub const ACCOUNT_BANNED: &str = "Conta banida.";
pub const ACCOUNT_ALREADY_CONNECTED: &str = "Conta já conectada.";
pub const SERVER_STARTING: &str = "Servidor ainda iniciando; tente de novo.";
pub const TICKET_REFUSED: &str = "O jogo recusou o bilhete.";
pub const SELECTION_REFUSED: &str = "O jogo não deixou escolher o personagem.";
pub const SERVER_CLOSED_CONNECTION: &str = "O servidor fechou a conexão.";

/// Login refused for a reason this table does not name.
pub fn login_refused(reason: char) -> String {
    format!("Entrada recusada ({reason}).")
}

pub fn server_refused(reason: &str) -> String {
    format!("Servidor recusou ({reason}).")
}

/// Character creation refused by the game server.
pub fn creation_refused(reason: &CreationRefusal) -> String {
    match reason {
        CreationRefusal::NameTaken => "Criação recusada: esse nome já existe.".into(),
        CreationRefusal::AccountFull => "Criação recusada: a conta não tem mais vaga.".into(),
        CreationRefusal::Failed => "Criação recusada: nome ou classe inválidos.".into(),
        CreationRefusal::Other(other) => format!("Criação recusada ({other})."),
    }
}

pub fn password_error(e: &dyn std::fmt::Display) -> String {
    format!("Senha: {e}")
}

pub fn network_error(e: &dyn std::fmt::Display) -> String {
    format!("Rede: {e}")
}

pub fn protocol_error(e: &dyn std::fmt::Display) -> String {
    format!("Protocolo: {e}")
}

pub fn could_not_connect(address: &str, e: &dyn std::fmt::Display) -> String {
    format!("Não conectou em {address}: {e}")
}

pub fn address_without_ip(address: &str) -> String {
    format!("Endereço sem IP: {address}")
}

pub fn map_not_in_pack(map: i64) -> String {
    format!("O mapa {map} não está no pacote de dados.")
}

// ------------------------------------------------------------ lists

pub fn server_row(id: impl std::fmt::Display, online: bool) -> String {
    format!("Servidor {id} {}", if online { "(ligado)" } else { "(desligado)" })
}

pub fn character_row(name: &str, level: impl std::fmt::Display) -> String {
    format!("{name} - nível {level}")
}

/// Breed shown by number when the lang has no name for it.
pub fn breed_by_number(n: impl std::fmt::Display) -> String {
    format!("Classe {n}")
}

// ------------------------------------------------------------ game panel

pub fn life(current: impl std::fmt::Display, max: impl std::fmt::Display) -> String {
    format!("Vida {current}/{max}")
}

pub fn ap_mp(ap: impl std::fmt::Display, mp: impl std::fmt::Display) -> String {
    format!("PA {ap}  PM {mp}")
}

pub fn kamas(k: impl std::fmt::Display) -> String {
    format!("Kamas {k}")
}

pub fn pods(used: impl std::fmt::Display, max: impl std::fmt::Display) -> String {
    format!("Carga {used}/{max}")
}

/// Map label when the lang has no area name for it.
pub fn map_by_number(id: impl std::fmt::Display) -> String {
    format!("Mapa {id}")
}

// ------------------------------------------------------------ window client (terminal)

pub const CLIENT_HELP: &str = "Uso: client [opções]
  --login HOST:PORTA    login (padrão 127.0.0.1:450)
  --account NOME        conta já escrita na tela de entrada
  --password SENHA      senha já escrita na tela de entrada
  --server N            servidor escolhido sozinho, se for o único
  --pack PASTA          pacote de dados (padrão: DOFUS_RETRO_DADOS)
  --client-dir PASTA    pasta do cliente original (mapas que o pacote não tenha)
  --synthetic           mundo sintético: pacote inventado e servidor falso dentro do programa
  --headless SEG        roda sem janela por SEG segundos (prova de fumaça)
  --capture ARQ.png     com --headless, grava o último quadro";

pub fn option_needs_value(option: &str) -> String {
    format!("{option} precisa de valor")
}

pub fn unknown_option(option: &str) -> String {
    format!("opção desconhecida: {option}")
}

pub const INVALID_SERVER: &str = "servidor inválido";
pub const INVALID_SECONDS: &str = "segundos inválidos";
pub const INVALID_BREED: &str = "classe inválida";
pub const INVALID_GENDER: &str = "sexo inválido";
pub const GENDER_RANGE: &str = "sexo é 0 ou 1";
pub const INVALID_TIME: &str = "tempo inválido";
pub const INVALID_WAIT: &str = "espera inválida";
pub const INVALID_TARGET: &str = "alvo inválido (use 300 ou b300)";

pub fn no_sound(e: &dyn std::fmt::Display) -> String {
    format!("sem som: {e}")
}

pub fn synthetic_pack_not_written(e: &dyn std::fmt::Display) -> String {
    format!("não gravou o pacote sintético: {e}")
}

pub fn fake_server_not_started(e: &dyn std::fmt::Display) -> String {
    format!("não ligou o servidor falso: {e}")
}

pub fn synthetic_world(pack: &str, login: &str) -> String {
    format!("mundo sintético: pacote em {pack}, servidor em {login}")
}

pub fn data_pack_error(folder: &str, e: &dyn std::fmt::Display) -> String {
    format!("pacote de dados em {folder}: {e}")
}

pub const NO_DATA_PACK: &str =
    "sem pacote de dados (DOFUS_RETRO_DADOS): só as telas de entrada; o mapa não será desenhado";

pub fn capture_error(e: &dyn std::fmt::Display) -> String {
    format!("captura: {e}")
}

pub fn final_screen(screen: &dyn std::fmt::Debug, notice: &dyn std::fmt::Debug) -> String {
    format!("tela final: {screen:?}; aviso: {notice:?}")
}

pub fn window_error(e: &dyn std::fmt::Display) -> String {
    format!("janela: {e}")
}

pub const BUILT_WITHOUT_WINDOW: &str =
    "compilado sem a feature `window`: use --features window,sound (ou --headless SEG)";

pub const WINDOW_TITLE: &str = "Dofus Retro (Rust)";

// ------------------------------------------------------------ headless client (terminal)

pub const HEADLESS_HELP: &str = "Uso: headless-client [opções]
  --login HOST:PORTA      login (padrão 127.0.0.1:450)
  --account NOME          conta (padrão tester)
  --password SENHA        senha (padrão tester)
  --name NOME             personagem a usar ou criar (padrão Provador)
  --breed N               classe na criação (padrão 8)
  --gender 0|1            sexo na criação (padrão 0)
  --server N              servidor de jogo (padrão 601)
  --version V             versão anunciada (padrão 1.39.8)
  --client-dir PASTA      pasta do cliente: confere e decifra o arquivo do mapa
  --timeout SEGUNDOS      tempo limite de cada espera (padrão 30)
  --wait SEGUNDOS         espera entre tentativas e antes do jogo (padrão 2)
  --use-login-host        usa o host do login também para o jogo
  --pack PASTA            pacote de dados (mapas em claro) para buscar caminho; padrão: DOFUS_RETRO_DADOS
  --walk ALVO             depois de entrar, anda (pode repetir): CÉLULA (busca o caminho) ou
                          DIREÇÃO+CÉLULA como a sonda (ex.: b300); acompanha a troca de mapa
  --time-per-cell MS      espera por célula antes de avisar o fim da ação (padrão 300)";

pub fn probe_ok(step: &str) -> String {
    format!("  ok  {step}")
}

pub fn probe_failed(e: &dyn std::fmt::Display) -> String {
    format!("  FALHOU  {e}")
}

pub fn probe_passed(steps: usize) -> String {
    format!("PROVA: {steps} passos, todos passaram")
}

pub fn probe_network_error(e: &dyn std::fmt::Display) -> String {
    format!("erro de rede: {e}")
}

pub fn probe_protocol_error(e: &dyn std::fmt::Display) -> String {
    format!("erro de protocolo: {e}")
}

pub fn probe_closed(expected: &str, recent: &dyn std::fmt::Debug) -> String {
    format!("o servidor fechou a conexão; esperava {expected}; recebi {recent:?}")
}

pub fn probe_timed_out(expected: &str, recent: &dyn std::fmt::Debug) -> String {
    format!("tempo esgotado esperando {expected}; recebi {recent:?}")
}

pub fn probe_map_file(e: &dyn std::fmt::Display) -> String {
    format!("arquivo do mapa: {e}")
}

pub fn probe_account_refused(reason: &dyn std::fmt::Display, detail: &str) -> String {
    format!("o login recusou a conta (AlE{reason}{detail})")
}

pub fn probe_account_accepted(account: &str) -> String {
    format!("login aceitou a conta \"{account}\" com senha cifrada")
}

pub fn probe_server_refused(server: &dyn std::fmt::Display, reason: &str) -> String {
    format!("o login não liberou o servidor {server} (AXE{reason})")
}

pub const PROBE_NO_SERVER_REPLY: &str = "o login não respondeu à escolha de servidor";

pub fn probe_game_address(host: &str, port: u16) -> String {
    format!("login entregou o servidor de jogo em {host}:{port}")
}

pub const PROBE_TICKET_REFUSED: &str = "o jogo recusou o bilhete (ATE)";

pub fn probe_character_list(count: usize) -> String {
    format!("jogo aceitou a entrada e listou {count} personagem(ns)")
}

pub fn probe_creation_refused(breed: &dyn std::fmt::Display, reason: &dyn std::fmt::Debug) -> String {
    format!("o jogo não criou o personagem da classe {breed} ({reason:?})")
}

pub fn probe_character_created(name: &str, breed: &dyn std::fmt::Display) -> String {
    format!("personagem \"{name}\" criado na classe {breed}")
}

pub fn probe_character_existed(name: &str) -> String {
    format!("personagem \"{name}\" já existia")
}

pub fn probe_missing_after_creation(name: &str) -> String {
    format!("\"{name}\" não apareceu na lista depois de criado")
}

pub fn probe_character_level(name: &str, level: &dyn std::fmt::Display, sprite: &dyn std::fmt::Display) -> String {
    format!("\"{name}\" está no nível {level} com a figura {sprite}")
}

pub const PROBE_SELECTION_REFUSED: &str = "o jogo não deixou escolher o personagem (ASE)";

pub fn probe_entered_map(name: &str, map: &dyn std::fmt::Display) -> String {
    format!("\"{name}\" entrou no mapa {map}")
}

pub const PROBE_MAP_CONTENT: &str = "o jogo mandou o conteúdo do mapa";

pub fn probe_no_map_file(prefix: &str) -> String {
    format!("o cliente não tem o arquivo do mapa {prefix}")
}

pub fn probe_not_decrypted(e: &dyn std::fmt::Display) -> String {
    format!("não decifrou com a chave recebida: {e}")
}

pub fn probe_map_decrypted(file: &str, width: u32, height: u32, cells: usize, walkable: usize) -> String {
    format!(
        "o arquivo do mapa ({file}) decifrou com a chave recebida: {width}x{height}, {cells} células, {walkable} andáveis"
    )
}

pub const PROBE_UNKNOWN_CELL: &str = "o jogo não disse em que célula o personagem está";
pub const PROBE_BAD_DIRECTION: &str = "direção fora de a..h";
pub const PROBE_NEEDS_CELLS: &str = "para buscar caminho, passe --pack ou --client-dir (células do mapa)";

pub fn probe_no_path(from: i32, to: impl std::fmt::Display) -> String {
    format!("não há caminho de {from} até {to}")
}

pub const PROBE_PATH_NOT_COMPRESSED: &str = "caminho sem compressão";

pub fn probe_path_refused(path: &str, from: i32) -> String {
    format!("o jogo recusou o caminho {path} a partir de {from} (GA;0)")
}

pub fn probe_walked(from: i32, to: i32, path: &str, action: u32) -> String {
    format!("andou de {from} até {to} pelo caminho {path} (ação {action})")
}

pub fn probe_changed_map(from: impl std::fmt::Display, to: impl std::fmt::Display, cell: &str) -> String {
    format!("trocou do mapa {from} para o mapa {to} na célula {cell}")
}
