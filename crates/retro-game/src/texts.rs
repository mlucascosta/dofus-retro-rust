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
pub const CHOOSE_CHARACTER: &str = "Escolha seu personagem";
pub const PLAY: &str = "Jogar";
pub const CREATE_CHARACTER: &str = "Criar um personagem";
pub const CHANGE_SERVER: &str = "Mudar de servidor";
pub const CHOOSE_SERVER: &str = "Escolha um servidor";
pub const SELECT: &str = "Selecionar";
pub const SPRITE_COLORS: &str = "Cores do personagem";
pub const CHARACTER_NAME: &str = "Nome do personagem";
pub const BACK: &str = "Voltar";
pub const VALIDATE: &str = "Validar";
pub const CLASS_HISTORY: &str = "História";
pub const SPELLS: &str = "Feitiços";
pub const CHOOSE_NICKNAME: &str = "Escolha um apelido";
pub const NICKNAME_INVALID: &str = "O apelido só pode ter letras, números, ponto, arroba e hífen.";
pub const NICKNAME_IS_ACCOUNT: &str = "O apelido não pode ser igual ao nome da conta.";
pub const NICKNAME_TAKEN: &str = "Este apelido já está em uso ou não é válido.";
pub const REGISTER_ACCOUNT_INVALID: &str = "O nome da conta só pode ter letras, números, ponto, arroba e hífen.";
pub const REGISTER_PASSWORD_SHORT: &str = "A senha precisa de pelo menos 5 caracteres.";
pub const REGISTER_PASSWORD_DIFFERENT: &str = "As senhas não são iguais.";
pub const OK: &str = "OK";
pub const CANCEL: &str = "Cancelar";
pub const LEAVE_QUEUE: &str = "Sair da fila";
pub const ACCOUNT_LABEL: &str = "Conta";
pub const PASSWORD_LABEL: &str = "Senha";
pub const FORGOT_PASSWORD: &str = "Esqueceu a senha?";
pub const ADVANCED_OPTIONS: &str = "Opções avançadas";
pub const MEMBERS: &str = "Vantagens da assinatura";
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
pub const SUBSCRIBE: &str = "Registrar";
pub const SERVER_CLOSED: &str = "Este servidor está fechado.";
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
  --capture ARQ.png     com --headless, grava o último quadro
  --enter              com --headless, confirma sozinho a entrada, o servidor e o personagem
  --script tutorial     com --headless, joga o começo do tutorial (saídas até o primeiro NPC, diálogo e missão)
  --volume N            volume do som de 0 a 100 (padrão 100)
  --script steps:...    passos ligados por +: console:TEXTO, level200, talk:NPC, answer:P:R, closed, walk:M:C, exit:M:C:D, fight:MONSTRO
  --character NOME      personagem escolhido na lista (padrão: o primeiro)
  --from N              com --script, começa no passo N (o personagem já fez os anteriores)
  --record PASTA        com --headless, grava em PASTA um quadro PNG a cada passo (tela, mapa, diálogo, luta)
    --every MS          e também a cada MS milissegundos (padrão 1000; 0 = só a cada passo)
  --shot PASTA          sem servidor e sem janela: grava em PASTA o quadro de um mapa do pacote
    --map N             mapa (obrigatório com --shot)
    --cell N            célula do personagem (padrão: a andável mais perto do meio)
    --sprite N          figura do personagem (padrão: 80, se o pacote tiver)
    --fight             grava também dois quadros de luta: posicionamento e um turno com o alcance
    --time MS           instante do relógio do quadro (animados andam com ele; padrão 0)";

pub fn unknown_script(name: &str) -> String {
    format!("roteiro desconhecido: {name} (há: tutorial)")
}

pub fn script_outcome(outcome: &str) -> String {
    format!("roteiro: {outcome}")
}

pub fn frames_recorded(count: usize, folder: &str) -> String {
    format!("{count} quadros gravados em {folder}")
}

pub fn option_needs_value(option: &str) -> String {
    format!("{option} precisa de valor")
}

pub fn unknown_option(option: &str) -> String {
    format!("opção desconhecida: {option}")
}

pub const INVALID_SERVER: &str = "servidor inválido";
pub const INVALID_SECONDS: &str = "segundos inválidos";
pub const INVALID_NUMBER: &str = "número inválido";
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
  --account NOME          conta (padrão conta)
  --password SENHA        senha (padrão senha)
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
  --fight                 depois de andar, entra numa luta contra um grupo de monstros do mapa e luta
  --admin TEXTO           linha para o console de administrador, já no mapa (pode repetir)
  --fight-time SEGUNDOS   tempo máximo da luta (padrão 240)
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

pub const PROBE_NO_MONSTERS: &str = "nenhum grupo de monstros alcançável neste mapa";
pub const PROBE_FIGHT_STARTED: &str = "a luta começou";
pub const PROBE_FIGHT_ON_THE_WAY: &str = "uma luta começou no caminho";

pub fn probe_fight_joined(group: i64, cell: i32) -> String {
    format!("entrou na luta contra o grupo {group} (célula {cell})")
}

pub fn probe_fight_over(my_turns: u32, ended: bool) -> String {
    if ended {
        format!("a luta acabou depois de {my_turns} turno(s) meu(s)")
    } else {
        format!("a luta não acabou no tempo; {my_turns} turno(s) meu(s)")
    }
}

pub fn probe_fight_play(casts: u32, moves: u32, won: bool) -> String {
    format!("lançou {casts} feitiço(s) e andou {moves} vez(es); {}", if won { "ganhou" } else { "não ganhou" })
}

pub fn probe_fight_damage(enemy_damage: i64, my_life: Option<(i64, i64)>) -> String {
    match my_life {
        Some((now, max)) => format!("tirou {enemy_damage} de vida dos inimigos; ficou com {now} de {max}"),
        None => format!("tirou {enemy_damage} de vida dos inimigos"),
    }
}

pub fn probe_admin(line: &str) -> String {
    format!("console: {line}")
}

pub fn probe_unknown(head: &str, n: usize, sample: &str) -> String {
    format!("  ??  mensagem não entendida: {head}... ({n}x), por exemplo: {sample}")
}

pub fn probe_already_there(cell: i32) -> String {
    format!("já estava na célula {cell}; nada a andar")
}

pub fn probe_walked(from: i32, to: i32, path: &str, action: u32) -> String {
    format!("andou de {from} até {to} pelo caminho {path} (ação {action})")
}

pub fn probe_changed_map(from: impl std::fmt::Display, to: impl std::fmt::Display, cell: &str) -> String {
    format!("trocou do mapa {from} para o mapa {to} na célula {cell}")
}

// ---------------------------------------------------------------- fight (C19)

pub const FIGHT_PLACEMENT: &str = "Posicionamento: clique numa c\u{e9}lula destacada; Enter = pronto.";
pub const FIGHT_MY_TURN: &str = "Seu turno. Enter passa o turno.";
pub const FIGHT_ENDED: &str = "Fim da luta.";
pub const CHALLENGE_MET: &str = "Desafio cumprido";
pub const CHALLENGE_LOST: &str = "Desafio perdido";

pub const FIGHT_END_WINNERS: &str = "Vencedores";
pub const FIGHT_END_LOSERS: &str = "Derrotados";

pub fn fight_end_title(won: bool) -> &'static str {
    if won {
        "Vit\u{f3}ria!"
    } else {
        "Derrota."
    }
}

/// A character line of the end panel.
pub fn fight_end_row(name: &str, level: i64, xp: i64, kamas: i64) -> String {
    format!("{name} (n\u{ed}vel {level})  XP +{xp}  Kamas +{kamas}")
}

/// An item known only by its model number.
pub fn item_model(model: u32) -> String {
    format!("objeto {model}")
}

pub fn fight_turn_of(name: &str) -> String {
    format!("Turno de {name}")
}

pub fn fighter_row(name: &str, life: i64, max_life: i64, current: bool) -> String {
    format!("{}{name} {life}/{max_life}", if current { "> " } else { "  " })
}

pub fn fight_seconds_left(s: u64) -> String {
    format!("{s} s")
}

/// The experience of the fight at the end: the amount won, and the bar of the level (from, now, to).
pub fn fight_xp_won(won: i64, now: i64, from: i64, to: i64) -> String {
    format!("XP +{won}  (nível: {from} / {now} / {to})")
}

/// The items won in the fight at the end: their names (or the number of the model) with the quantity each.
pub fn fight_items_won(names: &[String]) -> String {
    format!("Objetos ganhos: {}", names.join(", "))
}

/// The kamas won in the fight at the end.
pub fn fight_kamas_won(kamas: i64) -> String {
    format!("Kamas +{kamas}")
}

/// Why a fight request was not sent.
pub fn fight_refusal(e: crate::fight::FightRefusal) -> &'static str {
    use crate::fight::FightRefusal as R;
    match e {
        R::NotPlacement => "N\u{e3}o \u{e9} hora de posicionar.",
        R::NotAPlacementCell => "Essa c\u{e9}lula n\u{e3}o \u{e9} de posicionamento do seu time.",
        R::CellTaken => "C\u{e9}lula ocupada.",
        R::NotMyTurn => "N\u{e3}o \u{e9} o seu turno.",
        R::NoPath => "Sem caminho com os PM que restam.",
        R::NotEnoughAp => "PA insuficientes.",
        R::OutOfRange => "Fora do alcance.",
        R::NotInLine => "Esse feiti\u{e7}o s\u{f3} vai em linha reta.",
        R::NoLineOfSight => "Sem linha de vis\u{e3}o.",
        R::CellNotFree => "A c\u{e9}lula precisa estar livre.",
        R::UnknownSpell => "Feiti\u{e7}o sem dados no idioma.",
        R::TooManyCasts => "Esse feiti\u{e7}o j\u{e1} foi lan\u{e7}ado as vezes que pode neste turno.",
        R::TooManyOnTarget => "Esse feiti\u{e7}o j\u{e1} foi lan\u{e7}ado nesse alvo as vezes que pode neste turno.",
        R::Cooldown => "Esse feiti\u{e7}o ainda est\u{e1} recarregando.",
    }
}

// ---------------------------------------------------------------- frames without server (`client --shot`)

/// Name over the character in the frames.
pub const SHOT_CHARACTER: &str = "Provador";
/// Chat lines of the test frame of the map.
pub const SHOT_CHAT_NOTICE: &str = "Bem-vindo ao jogo.";
pub const SHOT_CHAT_LINE: &str = "Alguém quer formar um grupo?";
pub const SHOT_CHAT_REPLY: &str = "Eu vou, espere na porta.";

pub fn shot_written(file: &str) -> String {
    format!("quadro gravado: {file}")
}

pub fn shot_error(e: &dyn std::fmt::Display) -> String {
    format!("n\u{e3}o deu para gravar o quadro: {e}")
}

pub const SHOT_NEEDS_PACK: &str = "--shot precisa do pacote de dados (DOFUS_RETRO_DADOS ou --pack).";
pub const SHOT_NEEDS_MAP: &str = "--shot precisa de --map <n\u{fa}mero>.";

// ---------------------------------------------------------------- screens drawn from the pack, login (C17, step 3)

pub const BACK_BUTTON: &str = "Voltar";
/// Account typed in the login frame of `--shot`.
pub const SHOT_ACCOUNT: &str = "conta";
pub const NICKNAME_TITLE: &str = "Escolha seu apelido";
pub const QUEUE_TITLE: &str = "Fila de espera";
pub const TYPE_A_NICKNAME: &str = "Escreva um apelido.";
pub const CHOOSE_A_NICKNAME: &str = "Esta conta ainda não tem apelido: escolha um (é o nome que os outros veem).";
pub const NICKNAME_EQUALS_ACCOUNT: &str = "O apelido não pode ser igual ao nome da conta.";
pub const NICKNAME_REFUSED: &str = "Apelido inválido ou já usado (use letras, números, ponto, @ ou hífen).";
pub const DELETION_REFUSED: &str = "O personagem não foi apagado (resposta secreta errada ou personagem conectado).";
pub const READY_BUTTON: &str = "Pronto";
pub const END_TURN_BUTTON: &str = "Passar";
pub const GIVE_UP_BUTTON: &str = "Desistir";

pub fn confirm_delete(name: &str) -> String {
    format!("Clique de novo no X para apagar {name}.")
}

pub fn queue_position(position: u32, total: u32) -> String {
    if total > 0 {
        format!("Posição na fila: {position} de {total}")
    } else {
        format!("Posição na fila: {position}")
    }
}

pub fn server_name(id: impl std::fmt::Display) -> String {
    format!("Servidor {id}")
}

pub fn server_state(online: bool) -> String {
    (if online { "Disponível" } else { "Fechado" }).to_owned()
}

pub fn level(n: impl std::fmt::Display) -> String {
    format!("Nível {n}")
}

/// The tooltip of an item in the inventory: its name and its level.
pub fn item_tip(name: &str, item_level: u32) -> String {
    format!("{name} - {}", level(item_level))
}

/// Every login refusal (`AlE<reason><detail>`), in Portuguese.
pub fn login_refusal(reason: char, detail: &str) -> String {
    match reason {
        'f' => WRONG_CREDENTIALS.into(),
        'v' => VERSION_REFUSED.into(),
        'b' => ACCOUNT_BANNED.into(),
        'd' => ACCOUNT_ALREADY_CONNECTED.into(),
        'k' => {
            let p: Vec<&str> = detail.split('|').collect();
            let n = |i: usize| p.get(i).copied().unwrap_or("0");
            format!("Conta banida por {} dia(s), {} hora(s) e {} minuto(s).", n(0), n(1), n(2))
        }
        'm' => "Servidor em manutenção; tente mais tarde.".into(),
        'w' => "Servidor cheio; tente mais tarde.".into(),
        'p' => "Esta conta não tem acesso a este servidor.".into(),
        'r' => NICKNAME_EQUALS_ACCOUNT.into(),
        's' => NICKNAME_REFUSED.into(),
        o => login_refused(o),
    }
}

// ---------------------------------------------------------------- character windows (C18)

pub const STATS_TITLE: &str = "Características";
pub const SPELLS_TITLE: &str = "Feitiços";
pub const INVENTORY_TITLE: &str = "Inventário";
pub const QUESTS_TITLE: &str = "Missões";
pub const WORLD_MAP_TITLE: &str = "Mapa do mundo";
pub const FRIENDS_TITLE: &str = "Amigos";

pub fn spell_row(name: &str, level: impl std::fmt::Display) -> String {
    format!("{name} (nível {level})")
}

// ----- character windows (C18)
pub const LIFE: &str = "Vida";
pub const ENERGY: &str = "Energia";
pub const EXPERIENCE: &str = "Experiência";
pub const ACTION_POINTS: &str = "Pontos de ação";
pub const MOVEMENT_POINTS: &str = "Pontos de movimento";
pub const INITIATIVE: &str = "Iniciativa";
pub const PROSPECTING: &str = "Prospecção";
pub const KAMAS: &str = "Kamas";
pub const CAPITAL: &str = "Pontos de capital";
pub const RAISE: &str = "Subir";
pub const WEAR: &str = "Equipar";
pub const TAKE_OFF: &str = "Tirar";
pub const USE: &str = "Usar";
pub const DESTROY: &str = "Destruir";
pub const CONFIRM_DESTROY: &str = "Confirma?";

pub fn base_stat(b: retro_protocol::inventory::BaseStat) -> &'static str {
    use retro_protocol::inventory::BaseStat as B;
    match b {
        B::Vitality => "Vitalidade",
        B::Wisdom => "Sabedoria",
        B::Strength => "Força",
        B::Intelligence => "Inteligência",
        B::Chance => "Sorte",
        B::Agility => "Agilidade",
    }
}

pub fn stat_pair(name: &str, (now, max): (i64, i64)) -> String {
    format!("{name}: {now} / {max}")
}

pub fn stat_value(name: &str, value: i64) -> String {
    format!("{name}: {value}")
}

/// A base stat: what the character put in it and what equipment and effects add.
pub fn stat_parts(name: &str, base: i64, bonus: i64) -> String {
    let label = if name.is_empty() { String::new() } else { format!("{name}: ") };
    if bonus == 0 {
        format!("{label}{base}")
    } else {
        format!("{label}{base} ({bonus:+})")
    }
}

pub fn item_row(name: &str, quantity: u32, worn: bool) -> String {
    let n = if quantity > 1 { format!(" x{quantity}") } else { String::new() };
    let w = if worn { " [equipado]" } else { "" };
    format!("{name}{n}{w}")
}
pub const MY_JOBS: &str = "Meus ofícios";
pub const SPECIALIZATIONS: &str = "Especializações";
pub const SPELL_POINTS: &str = "Pontos de feitiço";

pub fn ap_cost(n: i64) -> String {
    format!("{n} PA")
}

/// Range of a spell in cells ("1-6 AL", or "3 AL" when it has no minimum).
pub fn spell_range(min: i64, max: i64) -> String {
    if min == 0 || min == max {
        format!("{max} AL")
    } else {
        format!("{min}-{max} AL")
    }
}

pub fn points_to_raise(n: i64) -> String {
    if n == 1 {
        "1 ponto para subir".to_owned()
    } else {
        format!("{n} pontos para subir")
    }
}
pub const LOAD: &str = "Peso";
pub const PICK_AN_ITEM: &str = "Escolha um item";

/// A dialog text the lang does not have: its number, so the dialog can still go on.
pub fn unknown_text(id: u32) -> String {
    format!("[texto {id}]")
}
pub const SHOP_TITLE: &str = "Loja";
pub const BUY: &str = "Comprar";
pub const SELL: &str = "Vender";

pub fn shop_offer(name: &str, price: i64) -> String {
    format!("{name}: {price} kamas")
}

pub fn quest_objective(text: &str, done: bool) -> String {
    format!("{} {text}", if done { "[x]" } else { "[ ]" })
}

// ----- trade between players
pub const TRADE: &str = "Trocar";
pub const ACCEPT: &str = "Aceitar";
pub const REFUSE: &str = "Recusar";
pub const MORE_KAMAS: &str = "+10 kamas";
pub const NO_KAMAS: &str = "Zerar";
pub const PUT: &str = "Pôr";
pub const TAKE_BACK: &str = "Tirar";
pub const CONFIRM_TRADE: &str = "Confirmar";
pub const NOT_READY: &str = "Desfazer";
pub const LEAVE: &str = "Sair";

pub fn trade_asked(name: &str) -> String {
    format!("{name} quer trocar com você")
}

pub fn trade_waiting(name: &str) -> String {
    format!("Esperando a resposta de {name}")
}

pub fn trade_my_kamas(k: i64) -> String {
    format!("Meus kamas na troca: {k}")
}

pub fn trade_their_kamas(name: &str, k: i64) -> String {
    format!("Oferta de {name}: {k} kamas")
}

pub fn trade_mine(name: &str, have: u32, offered: u32) -> String {
    format!("{name} x{have} (na troca: {offered})")
}

pub fn trade_ready(mine: bool, theirs: bool) -> String {
    let mark = |b: bool| if b { "[x]" } else { "[ ]" };
    format!("Pronto: eu {} / o outro {}", mark(mine), mark(theirs))
}

// ----- bank
pub const BANK_TITLE: &str = "Banco";
pub const IN_THE_BANK: &str = "--- No banco ---";
pub const DEPOSIT_KAMAS: &str = "+10 kamas";
pub const WITHDRAW_KAMAS: &str = "-10 kamas";
pub const STORE: &str = "Guardar";
pub const TAKE_OUT: &str = "Retirar";

pub fn bank_kamas(k: i64) -> String {
    format!("Kamas no banco: {k}")
}

// ----- jobs
pub const NO_JOBS: &str = "Nenhum ofício aprendido.";
/// Headings of the job viewer: the skills of the job and the tool in hand.
pub const JOB_SKILLS: &str = "Competências";
pub const JOB_TOOL: &str = "Ferramenta";
/// The recipe list on the left of the workbench.
pub const RECIPES_WINDOW: &str = "Receitas do ofício atual";
pub const RECIPES: &str = "Receitas";
pub const RECIPES_FILTER: &str = "Filtro";
pub const NO_RECIPES: &str = "Nenhuma receita para esta bancada.";
pub const JOB_NO_TOOL: &str = "Nenhuma ferramenta na mão.";
/// Options tab of the job viewer (`JobOptionsViewer`).
pub const JOB_OPTIONS_TITLE: &str = "Opções de Referência";
pub const JOB_NOT_FREE: &str = "Deve pagar";
pub const JOB_FREE_IF_FAILED: &str = "Livre ao falhar.";
pub const JOB_RESOURCES_NEEDED: &str = "Não fornecer nenhum recurso";
pub const JOB_MIN_INGREDIENTS: &str = "Número mínimo de ingredientes";
pub const JOB_PUBLIC_ON: &str = "Modo Público (ativado)";
pub const JOB_PUBLIC_OFF: &str = "Modo Público (desativado)";
pub const JOB_PUBLIC_HELP: &str =
    "No modo público, você aparece na Lista de Artesãos e os outros jogadores podem lhe pedir trabalhos.";
pub const ENABLE: &str = "Ativar";
pub const DISABLE: &str = "Desativar";
/// Tabs of the job viewer.
pub const JOB_TAB_SKILLS: &str = "Características";
pub const JOB_TAB_RECIPES: &str = "Receitas";
pub const JOB_TAB_OPTIONS: &str = "Opções";

pub fn job_row(name: &str, level: u32, (floor, now, ceiling): (i64, i64, i64)) -> String {
    format!("{name}: nível {level} (experiência {} de {})", now - floor, ceiling - floor)
}

/// A gathering skill: how much it gives and how long it takes.
pub fn gather_skill(name: &str, least: i64, most: i64, time_ms: i64) -> String {
    let seconds = time_ms as f32 / 1000.0;
    format!("  {name}: {least} a {most}, {seconds:.1} s")
}

/// A crafting skill: how many ingredient slots it has and its chance of success.
pub fn craft_skill(name: &str, slots: i64, chance: i64) -> String {
    format!("  {name}: {slots} espaços, {chance}%")
}

// ----- friends and enemies
pub const ENEMIES: &str = "Inimigos";
pub const NOBODY: &str = "  (ninguém)";
pub const REMOVE: &str = "Remover";
pub const ADD_FRIEND: &str = "Adicionar aos amigos";
pub const ADD_ENEMY: &str = "Adicionar aos inimigos";

/// A friend or an enemy: the nickname of the account and, when connected, the character and its level.
pub fn friend_row(nickname: &str, character: Option<&str>, level: Option<u32>) -> String {
    match (character, level) {
        (Some(c), Some(l)) => format!("  {nickname} ({c}, nível {l})"),
        (Some(c), None) => format!("  {nickname} ({c})"),
        (None, _) => format!("  {nickname} (desconectado)"),
    }
}

pub fn friend_refused(reason: &str) -> String {
    match reason.chars().next() {
        Some('f') => "Esse jogador não foi encontrado.".to_owned(),
        Some('a') => "Esse jogador já está na lista.".to_owned(),
        Some('y') => "Você não pode adicionar a si mesmo.".to_owned(),
        _ => "Não foi possível adicionar esse jogador.".to_owned(),
    }
}

// ----- group
pub const PARTY_TITLE: &str = "Grupo";
pub const INVITE_TO_PARTY: &str = "Convidar para o grupo";
pub const LEAVE_PARTY: &str = "Sair do grupo";
pub const NO_PARTY: &str = "Você não está em um grupo.";
pub const KICK: &str = "Expulsar";

pub fn party_invited(from: &str) -> String {
    format!("{from} convidou você para o grupo")
}

pub fn party_waiting(to: &str) -> String {
    format!("Esperando a resposta de {to}")
}

pub fn party_member(name: &str, level: Option<u32>, life: Option<(i64, i64)>, leader: bool) -> String {
    let level = level.map(|l| format!(", nível {l}")).unwrap_or_default();
    let life = life.map(|(now, max)| format!(", vida {now}/{max}")).unwrap_or_default();
    format!("{name}{level}{life}{}", if leader { " [líder]" } else { "" })
}

pub fn party_refused(reason: &str) -> String {
    match reason.chars().next() {
        Some('n') => "Esse jogador não foi encontrado.".to_owned(),
        Some('a') => "Esse jogador já está em um grupo.".to_owned(),
        Some('f') => "O grupo está cheio.".to_owned(),
        _ => "Não foi possível convidar esse jogador.".to_owned(),
    }
}

// ----- emotes
pub const EMOTES_TITLE: &str = "Emotes";
pub const TURN: &str = "Virar o personagem";
pub const TURN_LEFT: &str = "Esquerda";
pub const TURN_RIGHT: &str = "Direita";
pub const DO_EMOTE: &str = "Fazer";

// ----- world map
pub const UNKNOWN_PLACE: &str = "Este mapa não está no mapa do mundo.";
pub const SUBAREA: &str = "Subárea";
pub const AREA: &str = "Área";
pub const WORLD: &str = "Região";
pub const NORTH: &str = "Norte";
pub const SOUTH: &str = "Sul";
pub const WEST: &str = "Oeste";
pub const EAST: &str = "Leste";
pub const NO_MAP: &str = "(nada)";
/// The three marks of the drawn surroundings: where the character is, a map, no map.
pub const MAP_HERE: &str = "[@]";
pub const MAP_THERE: &str = "[ ]";
pub const MAP_NOTHING: &str = " . ";

pub fn map_position(x: i32, y: i32) -> String {
    format!("Posição: [{x}, {y}]")
}

pub fn map_place(label: &str, name: &str) -> String {
    format!("{label}: {name}")
}

// ----- guild
pub const GUILD_TITLE: &str = "Guilda";
pub const INVITE_TO_GUILD: &str = "Convidar para a guilda";
pub const NO_GUILD: &str = "Você não está em uma guilda.";

pub fn guild_invited(from: &str, guild: &str) -> String {
    format!("{from} convidou você para a guilda {guild}")
}

pub fn guild_heading(name: &str, level: u32, (floor, now, ceiling): (i64, i64, i64)) -> String {
    format!("{name}: nível {level} (experiência {} de {})", now - floor, ceiling - floor)
}

/// A member: level, rank (1 is the leader) and whether connected.
pub fn guild_member(name: &str, level: Option<u32>, rank: Option<u32>, connected: bool) -> String {
    let level = level.map(|l| format!(", nível {l}")).unwrap_or_default();
    let rank = match rank {
        Some(1) => ", líder".to_owned(),
        Some(r) if r > 1 => format!(", cargo {r}"),
        _ => String::new(),
    };
    format!("  {name}{level}{rank}{}", if connected { "" } else { " (desconectado)" })
}

pub fn guild_refused(reason: &str) -> String {
    match reason.chars().next() {
        Some('u') => "Esse jogador não foi encontrado.".to_owned(),
        Some('a') => "Esse jogador já está em uma guilda.".to_owned(),
        Some('o') => "Esse jogador está ocupado.".to_owned(),
        Some('d') => "Você não tem esse direito na guilda.".to_owned(),
        Some('c') => "O convite foi recusado.".to_owned(),
        _ => "Não foi possível fazer isso na guilda.".to_owned(),
    }
}

/// A skill started on an object: the name of the object and how long it takes.
pub fn skill_started(object: &str, duration_ms: u64) -> String {
    let seconds = duration_ms.div_ceil(1000);
    if object.is_empty() {
        format!("Usando a habilidade ({seconds} s)...")
    } else {
        format!("{object}: usando a habilidade ({seconds} s)...")
    }
}

pub const GATHER_READY: &str = "Pronto para uso";
pub const GATHER_IN_USE: &str = "Em uso";
pub const GATHER_SPENT: &str = "Esgotado, aguarde";

/// A line of the menu of an object: the skill, the job it belongs to and the level the character has in it.
pub fn gather_skill_row(skill: &str, job: &str, level: u32) -> String {
    format!("{skill} ({job}, nível {level})")
}

/// What a skill gave when it ended.
pub fn quantity_gained(quantity: u32) -> String {
    format!("Você obteve +{quantity}.")
}

pub const CRAFT_TITLE: &str = "Bancada";
pub const CRAFT_MAKE_ROW: &str = "Criar com estes ingredientes";
pub const CRAFT_MAKE: &str = "Criar";
/// Bag section of the items whose kind is unknown.
pub const OTHER_ITEMS: &str = "Outros";
/// Heading of the worn items in the inventory list.
pub const WORN_ITEMS: &str = "Equipados";
/// Headings of the quest list.
pub const QUESTS_IN_PROGRESS: &str = "Em andamento";
pub const QUESTS_FINISHED: &str = "Terminadas";

pub const IN_THE_BAG: &str = "--- Na bolsa ---";

/// The heading of the workbench: the skill and how many ingredients are in.
pub fn craft_heading(skill: &str, used: usize, slots: u32) -> String {
    format!("{skill}: {used} de {slots} ingredientes")
}

/// One ingredient of a recipe: the quantity and the name.
pub fn craft_ingredient(name: &str, quantity: u32) -> String {
    format!("{quantity} {name}")
}

/// A recipe of the workbench: what it makes and what it asks for.
pub fn craft_recipe_line(item: &str, ingredients: &str) -> String {
    format!("{item}: {ingredients}")
}

/// What the ingredients on the workbench make, by the recipes of the lang.
pub fn craft_recipe(item: Option<&str>) -> String {
    match item {
        Some(i) => format!("Receita: {i}"),
        None => "Receita: nenhuma conhecida com estes ingredientes".to_owned(),
    }
}

/// How the last crafting attempt went, with the name of what was made.
pub fn craft_result(r: retro_protocol::inventory::CraftResult, made: Option<&str>) -> String {
    use retro_protocol::inventory::CraftResult as R;
    match (r, made) {
        (R::Made(_), Some(i)) => format!("Criado: {i}"),
        _ => craft_notice(r).to_owned(),
    }
}

/// The notice of a crafting attempt.
pub fn craft_notice(r: retro_protocol::inventory::CraftResult) -> &'static str {
    use retro_protocol::inventory::CraftResult as R;
    match r {
        R::Made(_) => "Criação concluída.",
        R::Failed => "A criação falhou; os ingredientes se perderam.",
        R::Impossible => "Não é possível criar nada com estes ingredientes.",
    }
}

/// The price of what a shop sells, under the item.
pub fn shop_price(price: i64) -> String {
    format!("{price} kamas")
}

/// The last attempt at a workbench, in a word or two (under the slot of what is made).
pub fn craft_short(r: retro_protocol::inventory::CraftResult) -> &'static str {
    use retro_protocol::inventory::CraftResult as R;
    match r {
        R::Made(_) => "Criado",
        R::Failed => "Falhou",
        R::Impossible => "Nada a criar",
    }
}

/// How many quests the book has.
pub fn quests_count(n: usize) -> String {
    match n {
        0 => "Nenhuma missão".to_owned(),
        1 => "1 missão".to_owned(),
        _ => format!("{n} missões"),
    }
}

/// A text of the pack lang as a fixed label: the marks of the lang resolved for one thing (plural `{~p...}` and
/// feminine `{~f...}` parts dropped, singular and masculine kept, the ones that depend on a number kept), and the first
/// letter in capital.
pub fn fixed_label(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find("{~") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let mark = &after[..end];
        let mut c = mark.chars();
        if let Some(kind) = c.next() {
            if !matches!(kind, 'p' | 'f') {
                out.push_str(c.as_str());
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    let mut c = out.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => out,
    }
}

pub const ADD: &str = "Adicionar";
pub const ADD_A_FRIEND: &str = "Adicionar um amigo";
pub const ADD_AN_ENEMY: &str = "Adicionar um inimigo";

/// How many of the list are connected now.
pub fn friends_count(connected: usize) -> String {
    match connected {
        0 => "Ninguém conectado".to_owned(),
        1 => "1 conectado".to_owned(),
        _ => format!("{connected} conectados"),
    }
}

/// Level, rank and connection of a guild member, at the right end of the row.
pub fn guild_member_state(level: Option<u32>, rank: Option<u32>, connected: bool) -> String {
    let mut v = Vec::new();
    if let Some(l) = level {
        v.push(format!("nível {l}"));
    }
    if rank == Some(1) {
        v.push("líder".to_owned());
    }
    if !connected {
        v.push("desconectado".to_owned());
    }
    v.join(", ")
}

/// How many members the guild has and how many are connected.
pub fn guild_count(members: usize, connected: usize) -> String {
    let m = if members == 1 { "1 membro".to_owned() } else { format!("{members} membros") };
    format!("{m}, {connected} conectado{}", if connected == 1 { "" } else { "s" })
}

/// A text of the server with its simple HTML tags (`<font...>`, `<b>`) taken out.
/// Notices whose params are numbers of things with a name: (lang key, param position from 0, what it names).
/// Items received or lost, quests started, updated or done.
pub const NAMED_PARAMS: [(&str, usize, &str); 5] = [
    ("INFOS_21", 1, "item"),
    ("INFOS_22", 1, "item"),
    ("INFOS_54", 0, "quest"),
    ("INFOS_55", 0, "quest"),
    ("INFOS_56", 0, "quest"),
];

/// The params of a notice with the numbers of items and quests turned into their names (`names` keyed
/// `item:<n>` and `quest:<n>`); params without a known name stay as they came.
pub fn named_params(code: &str, params: &str, names: &std::collections::BTreeMap<String, String>) -> String {
    let mut chars = code.chars();
    let key = chars
        .next()
        .and_then(|c| c.to_digit(10))
        .and_then(|d| NOTICE_KINDS.get(d as usize))
        .zip(chars.as_str().parse::<u32>().ok())
        .map(|(k, n)| format!("{k}{n}"));
    let mut values: Vec<String> = params.split('~').map(str::to_owned).collect();
    for (k, i, what) in NAMED_PARAMS {
        if key.as_deref() == Some(k) {
            if let Some(v) = values.get_mut(i) {
                if let Some(name) = names.get(&format!("{what}:{v}")) {
                    *v = name.clone();
                }
            }
        }
    }
    values.join("~")
}

/// Lang key prefixes of the server notices, by the first digit of the code: 0 information, 1 error, 2 PvP.
pub const NOTICE_KINDS: [&str; 3] = ["INFOS_", "ERROR_", "PVP_"];

/// Other lang texts the game state keeps with the notices (it has no lang of its own).
pub const NOTICE_KEYS: [&str; 2] = ["NEW_LEVEL", "NEW_JOB_LEVEL"];

/// Title and button of the box of a new level (the text of the box is the `NEW_LEVEL` lang).
pub const LEVEL_UP_TITLE: &str = "Novo nível";
pub const LEVEL_UP_OK: &str = "OK";

/// The notice of a new level: the lang text with the level in it, in one line; without it, a short one.
pub fn level_up(templates: &std::collections::BTreeMap<String, String>, level: u32) -> String {
    match templates.get("NEW_LEVEL") {
        Some(t) => without_tags(&t.replace("%1", &level.to_string())).split_whitespace().collect::<Vec<_>>().join(" "),
        None => format!("Nível {level}."),
    }
}

/// The text of a server notice (`Im<kind><number>;<p1>~<p2>...`): the lang template with `%1`, `%2`... replaced by the
/// params and the markup removed. Without a template (or with an unknown kind), the raw code and params.
pub fn server_notice(
    templates: &std::collections::BTreeMap<String, String>,
    code: &str,
    params: Option<&str>,
) -> String {
    let raw = || format!("{code}{}", params.map(|p| format!(" ({p})")).unwrap_or_default());
    let mut chars = code.chars();
    let Some(kind) = chars.next().and_then(|c| c.to_digit(10)).and_then(|d| NOTICE_KINDS.get(d as usize)) else {
        return raw();
    };
    let Ok(number) = chars.as_str().parse::<u32>() else { return raw() };
    let Some(t) = templates.get(&format!("{kind}{number}")) else { return raw() };
    let values: Vec<&str> = params.map(|p| p.split('~').collect()).unwrap_or_default();
    let mut text = t.clone();
    // from the highest so that %1 does not eat the start of %10
    for (i, v) in values.iter().enumerate().rev() {
        text = text.replace(&format!("%{}", i + 1), v);
    }
    // the number the text speaks of decides singular or plural (the first param that is a number)
    let plural = values.iter().find_map(|v| v.trim().parse::<i64>().ok()).is_some_and(|n| n != 1);
    let text = lang_marks(&text, plural);
    // one chat line: the line breaks of the template become spaces
    without_tags(&text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Resolves the marks of a lang text: `{~p<x>}` gives `x` in the plural, `{~s<x>}` in the singular; `{~f<x>}`
/// (feminine) is dropped, since the text does not say; any other mark gives its content.
pub fn lang_marks(t: &str, plural: bool) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find("{~") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let mut c = after[..end].chars();
        match c.next() {
            Some('p') if plural => out.push_str(c.as_str()),
            Some('s') if !plural => out.push_str(c.as_str()),
            Some('p' | 's' | 'f') | None => {}
            Some(_) => out.push_str(c.as_str()),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

pub fn without_tags(t: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in t.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Life of a fighter on its card.
pub fn fighter_life(life: i64, max: i64) -> String {
    format!("Vida {life} / {max}")
}

/// A lasting effect on a fighter, with the turns left when it has them.
pub fn fighter_effect(text: &str, turns: Option<i64>) -> String {
    match turns {
        Some(1) => format!("{text} (1 turno)"),
        Some(n) if n > 1 => format!("{text} ({n} turnos)"),
        _ => text.to_owned(),
    }
}

/// The text of an effect of the effects lang with its values: `#1`, `#2`, `#3` take the first three values; a part
/// `{~1~2 x}` (shown only when the second value is there) keeps `x` only then; an effect without text in the lang
/// names its number.
pub fn effect_text(template: &str, effect: u32, values: &[String]) -> String {
    if template.is_empty() {
        return format!("Efeito {effect}");
    }
    let value = |i: usize| values.get(i).map(String::as_str).unwrap_or("");
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find("{~") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        // `{~1~2 x}`: x only when the second value is there
        let mark = &after[..end];
        let shown = mark.split_once(' ').map_or("", |(_, x)| x);
        if !value(1).is_empty() {
            out.push(' ');
            out.push_str(shown);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out.replace("#1", value(0))
        .replace("#2", value(1))
        .replace("#3", value(2))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// ----- chat, main menu, options, shortcuts and door code (`menus.rs`)

/// Names of the three tabs of the options window when the lang lacks them.
pub const OPTIONS_TAB_GENERAL: &str = "Geral";
pub const OPTIONS_TAB_AUDIO: &str = "Áudio";
pub const OPTIONS_TAB_DISPLAY: &str = "Exibir";
/// Title of the options window and of the shortcuts window.
pub const OPTIONS_TITLE: &str = "Opções";
pub const SHORTCUTS_TITLE: &str = "Atalhos do teclado";
/// An option whose name the lang lacks, and how an option reads when it is on and off.
pub const OPTION_UNNAMED: &str = "Opção";
pub const OPTION_ON: &str = "Sim";
pub const OPTION_OFF: &str = "Não";
/// Buttons of the options and shortcuts windows.
pub const OPTIONS_DEFAULT: &str = "Restaurar o padrão";
pub const SHORTCUTS_DEFAULT: &str = "Atalhos padrões";
/// Heads of the two columns of the shortcuts list.
pub const SHORTCUTS_DESCRIPTION: &str = "Descrição";
pub const SHORTCUTS_KEYS: &str = "Teclas";
/// Asked before the default keys replace the player's own.
pub const SHORTCUTS_RESET_ASK: &str =
    "Atenção! Se você restaurar os atalhos padrões, perderá os atalhos personalizados";
/// Said when a key is already bound, and shown on the key of a row waiting for one.
pub const SHORTCUT_USED: &str = "Este atalho já é usado.";
pub const SHORTCUT_WAITING: &str = "...";
/// Asked of the player who is binding a key: the action is `%1`.
pub fn shortcut_ask(action: &str) -> String {
    format!("Digite um atalho para a ação: '{action}'!")
}
/// Tips of the buttons of the main menu.
pub const MENU_OPTIONS_TIP: &str = "Menu de opções";
pub const MENU_QUIT_TIP: &str = "Seleção de personagem / Desconectar / Sair";
pub const MENU_HELP_TIP: &str = "Manual do Jogador";
pub const MENU_BUGS_TIP: &str = "Relatar um bug";
pub const MENU_SUBSCRIBE_TIP: &str = "Assinar";
/// Tips of the chat buttons, and of the filters (by the number of the filter).
pub const CHAT_SHOW_MORE: &str = "Aumentar / Diminuir a janela de bate-papo";
pub const CHAT_SHOW_SMILEYS: &str = "Smileys e emoticons";
pub const CHAT_MENU: &str = "Menu de bate-papo";
pub fn chat_filter_tip(filter: u8) -> &'static str {
    match filter {
        0 => "Exibir / Ocultar as mensagens de informação.",
        1 => "Exibir / Ocultar mensagens de erro.",
        2 => "Exibir / Ocultar mensagens comuns.",
        3 => "Exibir / Ocultar mensagens privadas, de grupo ou de equipe.",
        4 => "Exibir / Ocultar mensagens da guilda.",
        5 => "Exibir / Ocultar as mensagens de conquista de território e de alinhamento.",
        6 => "Exibir / Ocultar mensagens de recrutamento.",
        7 => "Exibir / Ocultar mensagens de comércio.",
        8 => "Exibir / Ocultar mensagens do canal de novatos.",
        _ => "Exibir / Ocultar as mensagens de evento.",
    }
}
/// Door code window: what it asks, and its buttons.
pub const KEYCODE_ASK: &str = "Digite o código de oito dígitos.";
pub const KEYCODE_NO_CODE: &str = "Nenhum código";
pub const KEYCODE_INCOMPLETE: &str = "O código tem oito dígitos.";
/// Name of a key in the shortcuts list (the keys the lang names are read from it; these are for the ones a player binds).
pub fn key_name(code: u32) -> String {
    match code {
        8 => "Apagar".to_owned(),
        13 => "Enter".to_owned(),
        27 => "Esc.".to_owned(),
        32 => "Barra de Espaço".to_owned(),
        33 => "Página Ant.".to_owned(),
        34 => "Página Seg.".to_owned(),
        37 => "Esquerda".to_owned(),
        38 => "Cima".to_owned(),
        39 => "Direita".to_owned(),
        40 => "Baixo".to_owned(),
        46 => "Del".to_owned(),
        48..=57 => char::from_u32(code).map(String::from).unwrap_or_default(),
        65..=90 => char::from_u32(code + 32).map(String::from).unwrap_or_default(),
        112..=123 => format!("F{}", code - 111),
        _ => format!("Tecla {code}"),
    }
}

// ---------------------------------------------------------------- conquest window

pub fn conquest_neutral() -> &'static str {
    "Você ainda não escolheu um lado."
}

pub fn conquest_side(side: i64) -> String {
    format!("Lado: {side}")
}

pub fn conquest_grade(grade: i64) -> String {
    format!("Grau: {grade}")
}

pub fn conquest_honor(honor: i64) -> String {
    format!("Honra: {honor}")
}

pub fn conquest_dishonor(dishonor: i64) -> String {
    format!("Desonra: {dishonor}")
}

pub fn conquest_wings(on: bool) -> &'static str {
    if on {
        "Asas: abertas"
    } else {
        "Asas: fechadas"
    }
}

pub fn conquest_world_share(percent: i32) -> String {
    format!("Mundo conquistado pelo seu lado: {percent}%")
}

pub fn conquest_area_share(percent: i32) -> String {
    format!("Área conquistada pelo seu lado: {percent}%")
}

pub fn conquest_bonus(world: i32, rank: i32) -> String {
    format!("Bônus: mundo {world}%, grau {rank}")
}

pub fn conquest_unknown() -> &'static str {
    "Sem informação do servidor."
}

pub fn conquest_no_prism() -> &'static str {
    "Esta sub-área não tem prisma."
}

pub fn conquest_prism_standing() -> &'static str {
    "O prisma desta sub-área está de pé."
}

pub fn conquest_prism_fighting() -> &'static str {
    "O prisma desta sub-área está em luta."
}

pub fn conquest_prism_placement() -> &'static str {
    "O prisma desta sub-área está em preparação de luta."
}

// ---------------------------------------------------------------- fight options and the fights of the map

pub fn fight_option_block_joiners() -> &'static str {
    "Bloquear a entrada de outros jogadores"
}

pub fn fight_option_party_only() -> &'static str {
    "Permitir só os membros do grupo"
}

pub fn fight_option_ask_help() -> &'static str {
    "Pedir ajuda"
}

pub fn fight_option_block_spectators() -> &'static str {
    "Bloquear os espectadores"
}

/// A fight of the list of the map: its number, whether it began, and how many are in each team.
pub fn fight_listing(id: i64, began: bool, first: u32, second: u32) -> String {
    let state = if began { "em andamento" } else { "em preparação" };
    format!("Luta {id} ({state}): {first} contra {second}")
}

// ---------------------------------------------------------------- administration console, lookup and moderation

pub fn admin_who_heading() -> &'static str {
    "\n<u>Lista dos jogadores em linha:</u>"
}

/// A line of `WHO`: name, number, class number, gender, level, map, and whether the player is in a fight.
pub fn admin_who_line(name: &str, id: i64, breed: u8, female: bool, level: u32, map: u32, fighting: bool) -> String {
    let gender = if female { "F" } else { "M" };
    let fight = if fighting { " Luta" } else { "" };
    format!("{name} ({id}) classe {breed} {gender} {level} mapa {map}{fight}")
}

pub fn admin_who_more(count: usize) -> String {
    format!("E mais {count} personagens")
}

pub fn admin_who_fighting_heading() -> &'static str {
    "\n<u>Lista dos jogadores em linha e em luta:</u>"
}

pub fn admin_nobody_fighting() -> &'static str {
    "Nenhum jogador em luta."
}

pub fn admin_character_not_found() -> &'static str {
    "O personagem não foi encontrado."
}

pub fn admin_character_missing() -> &'static str {
    "O personagem não existe."
}

pub fn admin_name_missing() -> &'static str {
    "É preciso dar o nome do personagem."
}

pub fn admin_invalid_value() -> &'static str {
    "Valor inválido."
}

pub fn admin_in_fight() -> &'static str {
    "O personagem está em luta."
}

pub fn admin_whois_heading(name: &str, account: &str) -> String {
    format!("Quem é o jogador {name} (conta {account}):")
}

pub fn admin_whois_account_line(index: usize, account: &str, characters: &str, banned: bool) -> String {
    let ban = if banned { " : banido" } else { "" };
    format!("[{index}] {account} - {characters}{ban}")
}

pub fn admin_map_info_heading(map: u32, players: usize) -> String {
    format!("==========\nMapa {map}: {players} jogador(es). Lista dos NPCs do mapa (número | célula):")
}

pub fn admin_map_info_npc(id: i64, cell: i32) -> String {
    format!("{id} | {cell}")
}

pub fn admin_state_set(state: u8) -> String {
    format!("Você mudou o estado do servidor para {state}.")
}

pub fn admin_items_heading() -> &'static str {
    "==========\nLista de objetos do personagem:"
}

pub fn admin_bank_heading() -> &'static str {
    "==========\nLista de objetos do banco:"
}

/// A line of an item list: number, model and quantity.
pub fn admin_item_line(id: u32, model: u32, quantity: u32) -> String {
    format!("{id} || modelo {model} || {quantity}")
}

pub fn admin_kamas_held(kamas: u64) -> String {
    format!("O personagem possui {kamas} kamas.\n==========")
}

pub fn admin_bank_kamas_held(kamas: i64) -> String {
    format!("A conta possui {kamas} kamas no banco.\n==========")
}

pub fn admin_jail_forbidden() -> &'static str {
    "É proibido prender um personagem que tem direitos de administração."
}

pub fn admin_jail_not_found() -> &'static str {
    "O personagem não foi encontrado ou está em luta."
}

pub fn admin_jail_invalid_place() -> &'static str {
    "O mapa ou a célula da prisão é inválido."
}

pub fn admin_jailed(name: &str) -> String {
    format!("O jogador {name} foi teleportado e preso.")
}

pub fn admin_freed(name: &str) -> String {
    format!("O jogador {name} foi teleportado ao ponto de salvamento.")
}

pub fn admin_not_in_jail(name: &str) -> String {
    format!("O jogador {name} não está preso.")
}

pub fn admin_ban_days_missing() -> &'static str {
    "Você não deu o número de dias: a conta fica banida sem prazo."
}

pub fn admin_banned(name: &str, account: &str, days: u64) -> String {
    let time = if days == 0 { "sem prazo".to_owned() } else { format!("por {days} dia(s)") };
    format!("Você expulsou e baniu o jogador {name} (conta {account}) {time}.")
}

pub fn admin_account_banned(account: &str) -> String {
    format!("Você baniu a conta {account}.")
}

pub fn admin_account_missing() -> &'static str {
    "A conta não foi encontrada."
}

pub fn admin_account_name_needed() -> &'static str {
    "É preciso dar o nome da conta."
}

pub fn admin_id_needed() -> &'static str {
    "É preciso dar o número do personagem."
}

pub fn admin_unbanned(name: &str) -> String {
    format!("Você desbaniu {name}.")
}

pub fn admin_kick_all() -> &'static str {
    "Todos serão expulsos."
}

/// What the player sees when the console bans an account while it is in a fight: the number of the information text.
pub const ADMIN_BANNED_IN_FIGHT_CODE: &str = "1201";

pub fn admin_revived(name: &str) -> String {
    format!("O jogador '{name}' foi ressuscitado.")
}

pub fn admin_restart_scheduled() -> &'static str {
    "Reinício programado."
}

pub fn admin_restart_already() -> &'static str {
    "Um reinício já está programado."
}

pub fn admin_restart_cancelled() -> &'static str {
    "Reinício cancelado."
}

pub fn admin_restart_none() -> &'static str {
    "Nenhum reinício está programado."
}

pub fn admin_restart_minutes(minutes: u64) -> String {
    if minutes <= 1 {
        format!("{minutes} minuto")
    } else {
        format!("{minutes} minutos")
    }
}

pub fn admin_restart_now() -> &'static str {
    "O reinício começou."
}

pub fn admin_fights_blocked_notice() -> &'static str {
    "Os combates estão bloqueados: o servidor vai reiniciar."
}

pub fn admin_fights_open_notice() -> &'static str {
    "Os combates foram liberados."
}

pub fn admin_no_information() -> &'static str {
    "Nenhuma informação."
}

pub fn admin_fights_blocked() -> &'static str {
    "Os combates foram bloqueados."
}

pub fn admin_fights_unblocked() -> &'static str {
    "Os combates foram desbloqueados."
}

pub fn admin_maps_blocked() -> &'static str {
    "Os mapas foram bloqueados."
}

pub fn admin_maps_unblocked() -> &'static str {
    "Os mapas foram desbloqueados."
}

pub fn admin_trades_blocked() -> &'static str {
    "Todas as trocas foram bloqueadas."
}

pub fn admin_trades_unblocked() -> &'static str {
    "As trocas foram desbloqueadas."
}

pub fn admin_frozen(on: bool) -> &'static str {
    if on {
        "O jogador está bloqueado."
    } else {
        "O jogador não está mais bloqueado."
    }
}

pub fn admin_aggro(name: &str, can: bool) -> String {
    if can {
        format!("{name} pode ser agredido agora.")
    } else {
        format!("{name} não pode mais ser agredido.")
    }
}

pub fn admin_max_players(max: u32) -> String {
    format!("O máximo de jogadores foi fixado em {max}.")
}

pub fn admin_spell_points_added(points: i64, name: &str) -> String {
    format!("Você adicionou {points} ponto(s) de feitiço a {name}.")
}

pub fn admin_capital_added(points: i64, name: &str) -> String {
    format!("Você adicionou {points} ponto(s) de capital a {name}.")
}

pub fn admin_inventory_cleared(count: usize, name: &str) -> String {
    format!("Você apagou {count} objeto(s) de {name}.")
}

pub fn admin_packet_sent(packet: &str) -> String {
    format!("O pacote foi enviado: {packet}")
}

pub fn admin_packet_sent_to(packet: &str, name: &str) -> String {
    format!("O pacote foi enviado: {packet} a {name}.")
}

pub fn admin_group_invalid() -> &'static str {
    "O grupo é inválido."
}

pub fn admin_group_commands(group: &str, part: bool) -> String {
    if part {
        format!("\nComandos encontrados para o grupo {group}:\n")
    } else {
        format!("\nComandos disponíveis para o grupo {group}:\n")
    }
}

pub fn admin_job_action_cancelled() -> &'static str {
    "A ação de ofício foi cancelada."
}

pub fn admin_walk_fast(on: bool) -> &'static str {
    if on {
        "A marcha instantânea foi ativada."
    } else {
        "A marcha instantânea foi desativada."
    }
}

pub fn admin_message_to_teleport(on: bool) -> &'static str {
    if on {
        "Você ativou o MP para TP."
    } else {
        "Você desativou o MP para TP."
    }
}

// ---- Console, lote 2 (spec 51 §8) ----

pub fn admin_points_shop(name: &str, points: u64) -> String {
    format!("{name} possui {points} ponto(s) de loja.")
}

pub fn admin_store_heading() -> &'static str {
    "==========\nObjetos na banca:"
}

pub fn admin_store_end() -> &'static str {
    "=========="
}

pub fn admin_online_reset(name: &str) -> String {
    format!("As variáveis do jogador {name} foram reiniciadas.")
}

pub fn admin_job_xp_added(xp: u64, job: u32, name: &str) -> String {
    format!("Você adicionou {xp} ponto(s) de experiência ao ofício {job} de {name}.")
}

pub fn admin_job_values_invalid() -> &'static str {
    "Valores inválidos."
}

pub fn admin_job_not_known() -> &'static str {
    "O jogador não possui o ofício pedido."
}

pub fn admin_job_invalid() -> &'static str {
    "Valor inválido."
}

pub fn admin_job_learned(job: u32, name: &str) -> String {
    format!("O ofício {job} foi aprendido por {name}.")
}

pub fn admin_job_deleted(job: u32, name: &str) -> String {
    format!("Você apagou o ofício {job} do personagem {name}.")
}

pub fn admin_job_forgotten_notice() -> &'static str {
    "Um ofício foi apagado do seu personagem."
}

pub fn admin_guild_missing() -> &'static str {
    "A guilda não existe."
}

pub fn admin_guild_renamed(name: &str) -> String {
    format!("Você renomeou a guilda para {name}.")
}

pub fn admin_guild_name_taken() -> &'static str {
    "Já existe uma guilda com esse nome."
}

pub fn admin_no_extra_monsters() -> &'static str {
    "Não existe nenhum monstro extra."
}

pub fn admin_rename_missing() -> &'static str {
    "O personagem não existe."
}

pub fn admin_rename_taken(name: &str) -> String {
    format!("O personagem {name} já existe.")
}

pub fn admin_renamed(old: &str, new: &str) -> String {
    format!("Você renomeou {old} para {new}.")
}

/// `LISTMAP`: the maps that stand on the position of the map the administrator is on, `number | ` for each one.
pub fn admin_map_list(x: i32, y: i32, maps: &str) -> String {
    format!("Mapas na posição ({x},{y}): {maps}")
}

/// `LISTMAP` on a map the data has no position for.
pub fn admin_map_position_unknown() -> &'static str {
    "A posição deste mapa não é conhecida."
}

pub fn admin_type_list(items: &str) -> String {
    format!("Modelos do tipo: {items}")
}

pub fn admin_item_set_missing(set: u32) -> String {
    format!("A panóplia {set} não existe.")
}

pub fn admin_item_set_created(set: u32) -> String {
    format!("Criação da panóplia {set} concluída.")
}

pub fn admin_reset_done(name: &str) -> String {
    format!("Você reiniciou as características de {name}.")
}

pub fn admin_reset_all_done() -> &'static str {
    "Você reiniciou as características de todos os personagens."
}

pub fn admin_log_toggled(on: bool) -> &'static str {
    if on {
        "Os registros do console foram ativados."
    } else {
        "Os registros do console foram desativados."
    }
}

// ---- Comandos de jogador, lote 2 (spec 51 §9) ----

pub fn player_channel_off() -> &'static str {
    "O seu canal geral está desativado."
}

pub fn player_all_on() -> &'static str {
    "O canal geral foi ativado."
}

pub fn player_all_off() -> &'static str {
    "O canal geral foi desativado."
}

pub fn player_all_wait(seconds: u64) -> String {
    format!("Você precisa esperar mais {seconds} segundo(s).")
}

pub fn player_all_prefix(hour: u64, minute: u64, name: &str) -> String {
    format!("<font color='#C35617'>[{hour:02}:{minute:02}] (Geral) {name}")
}

pub fn player_vip() -> &'static str {
    "BÔNUS VIP: voto x2, experiência x1,5, baús de objetos, .vida e .transfert, modo ilimitado, .interval e .pass"
}

pub fn player_not_in_bank() -> &'static str {
    "Você precisa estar no banco para transferir os objetos."
}

pub fn player_transferred(count: usize) -> String {
    format!("{count} objeto(s) transferido(s).")
}

pub fn player_master_no_group() -> &'static str {
    "Você não está em nenhum grupo."
}

pub fn player_master_not_leader() -> &'static str {
    "Você não é o líder do grupo."
}

pub fn player_pass_no_master() -> &'static str {
    "O seu personagem não tem um mestre."
}

pub fn player_interval_no_master() -> &'static str {
    "Você precisa estar em um grupo com um mestre para usar este comando."
}

// ---------------------------------------------------------------- wedding (spec 41 §35)

/// The name that speaks for the priest in the chat of the map.
pub fn wedding_priest_name() -> &'static str {
    "Sacerdote"
}

/// What a character says on the map when it answers yes at the wedding.
pub fn wedding_says_yes() -> &'static str {
    "Sim, aceito."
}

/// What a character says on the map when it answers no at the wedding.
pub fn wedding_says_no() -> &'static str {
    "Não, não aceito."
}

/// The priest asks the other one to answer.
pub fn wedding_priest_asks() -> &'static str {
    "Vocês dois aceitam se casar? Respondam agora."
}

/// The priest declares the wedding done.
pub fn wedding_priest_done() -> &'static str {
    "Eu os declaro casados. Que a união dure para sempre."
}

/// The map is told that one of the two is already married.
pub fn wedding_already_married(name: &str) -> String {
    format!("{name} já é casado(a)!")
}

/// The guild bought too soon after it was founded to buy a mount paddock.
pub fn park_buy_wait() -> &'static str {
    "A guilda precisa esperar um pouco antes de comprar um cercado."
}

/// The paddock still has mounts, so it cannot be put up for sale.
pub fn park_not_empty() -> &'static str {
    "O cercado precisa estar vazio para ser vendido."
}

/// The old owner of a paddock is told it was bought.
pub fn park_sold(price: u64) -> String {
    format!("O seu cercado foi vendido por {price} kamas.")
}

// ------------------------------------------------------------ travel, guild houses and house sale windows

/// One line of the zaap or zaapi list: where it goes and what it costs.
pub fn waypoint_row(map: &str, cost: u32) -> String {
    format!("{map} ({cost} kamas)")
}

/// The line of the zaap list that marks the save point.
pub fn waypoint_save_point(map: &str) -> String {
    format!("Ponto de salvamento: {map}")
}

/// The trip was refused by the server.
pub const WAYPOINT_REFUSED: &str = "Não foi possível viajar para este destino.";

/// One line of the houses of the guild: the owner and the coordinates when the server told them.
pub fn guild_house_row(owner: &str, coordinates: &str) -> String {
    if coordinates.is_empty() {
        format!("Casa de {owner}")
    } else {
        format!("Casa de {owner} [{coordinates}]")
    }
}

/// The house sale window asks for a price; zero takes the house off sale.
pub const HOUSE_SALE_HINT: &str = "Preço de venda em kamas (0 retira a casa da venda).";

// ------------------------------------------------------------ Temporis and the last windows

pub const TEMPORIS_GENERAL: &str = "Geral";
pub const TEMPORIS_DROP: &str = "Drops";
pub const TEMPORIS_CHALLENGE: &str = "Desafios";
pub const TEMPORIS_DOFUS: &str = "Dofus";

// ---------------------------------------------------------------- item sheet, bag filters, custom sets (C18)

/// The action button of the item sheet.
pub const ITEM_WEAR: &str = "Equipar";
pub const ITEM_TAKE_OFF: &str = "Desequipar";
pub const ITEM_USE: &str = "Usar";
/// The sheet's conditions tab has nothing to list (the client holds no conditions of an item).
pub const NO_CONDITIONS: &str = "Nenhuma condição";
/// The sheet's characteristics tab.
pub fn item_kind_row(kind: &str) -> String {
    format!("Tipo: {kind}")
}
/// The search window.
pub const ITEM_SEARCH_TITLE: &str = "Nome do item";
pub fn item_search_count(n: usize) -> String {
    format!("{n} item(ns) encontrado(s)")
}
/// The custom sets window: its title, the default name of a new set, and what a free place says.
pub const CUSTOM_SET_TITLE: &str = "Jogos de equipamento";
pub const CUSTOM_SET_EDIT_TITLE: &str = "Nome do jogo";
pub const CUSTOM_SET_ICON: &str = "Ícone";
pub fn custom_set_default_name(n: usize) -> String {
    format!("Jogo {n}")
}
/// What shows when an item is picked up from the ground or won.
pub fn item_found(name: &str, quantity: u32) -> String {
    if quantity > 1 {
        format!("Você obteve {quantity} x {name}")
    } else {
        format!("Você obteve {name}")
    }
}

// ---------------------------------------------------------------- job, guild, house and mount windows (C18)

/// The list of artisans and the card of one.
pub const CRAFTERS_JOB: &str = "Ofício";
pub const CRAFTER_CARD_TITLE: &str = "Artesão";
pub const CRAFTER_NAME: &str = "Nome";
pub const CRAFTER_LEVEL: &str = "Nível";
pub const CRAFTER_MAP: &str = "Mapa";
pub const CRAFTER_WORKSHOP: &str = "Na oficina";
pub const CRAFTER_PLACES: &str = "Vagas";
pub const CRAFTER_OPTIONS: &str = "Condições do serviço";
pub const CRAFTER_NOT_FREE: &str = "Serviço pago";
pub const CRAFTER_FREE_IF_FAILED: &str = "Grátis se falhar";
pub const CRAFTER_RESOURCES_NEEDED: &str = "Traga os recursos";
pub const CRAFTER_MESSAGE: &str = "Mensagem";
pub const CRAFTER_LOCATE: &str = "Localizar";
pub const CLOSE_BUTTON: &str = "Fechar";
pub const YES: &str = "Sim";
pub const NO: &str = "Não";
pub fn crafter_map(map: &str) -> String {
    format!("Mapa {map}")
}
/// The recipe card.
pub fn recipe_card(ingredients: usize) -> String {
    format!("{ingredients} ingrediente(s)")
}
/// The craft with a player, the forgemagus bench.
pub const SECURE_CRAFT_TITLE: &str = "Fabricação com um artesão";
pub const SECURE_CRAFT_READY: &str = "Pronto";
pub const SECURE_CRAFT_PAY: &str = "Pagar";
pub const SECURE_CRAFT_PAY_IF_SUCCESS: &str = "Pagar se der certo";
pub const FORGE_TITLE: &str = "Forjamagia";
pub const FORGE_ITEM: &str = "Item";
pub const FORGE_RUNE: &str = "Runa";
pub const FORGE_MAKE: &str = "Forjar";
pub const FORGE_CLEAR: &str = "Limpar";
/// The creation of a guild.
pub const GUILD_NAME: &str = "Nome da guilda";
pub const GUILD_EMBLEM: &str = "Brasão";
pub const GUILD_COLORS: &str = "Cores";
pub const GUILD_BACK: &str = "Fundo";
pub const GUILD_SYMBOL: &str = "Símbolo";
pub const GUILD_CREATE: &str = "Criar";
/// The card of a member: caption, rank, share, and the twelve rights in the order of the rows.
pub const MEMBER_NAME: &str = "Nome";
pub const MEMBER_RANK: &str = "Cargo";
pub const MEMBER_SHARE: &str = "Parte da experiência";
pub const MEMBER_RIGHTS: &str = "Direitos";
pub const MEMBER_MODIFY: &str = "Modificar";
pub const MEMBER_RIGHT_NAMES: [&str; 12] = [
    "Gerir os bônus",
    "Gerir os direitos",
    "Convidar",
    "Expulsar",
    "Gerir a experiência de todos",
    "Gerir a própria experiência",
    "Gerir os cargos",
    "Pôr coletor",
    "Coletar nos coletores",
    "Usar os cercados",
    "Arrumar os cercados",
    "Gerir as montarias dos outros",
];
pub fn member_rank(rank: u32) -> String {
    format!("{rank}º")
}
pub fn member_share(share: u32) -> String {
    format!("{share}%")
}
/// The chest of the collectors.
pub const COLLECTOR_TAKE: &str = "Recolher";
pub fn collector_row(placed_by: &str, x: i32, y: i32) -> String {
    format!("[{x}, {y}] {placed_by}")
}
/// The rights of a house of the guild: title, text, the four groups and their eight rows.
pub const HOUSE_RIGHTS_TITLE: &str = "Direitos da casa";
pub const HOUSE_RIGHTS_TEXT: &str = "Escolha o que os membros da guilda e os de fora podem fazer na casa.";
pub const HOUSE_RIGHT_GROUPS: [&str; 4] = ["Brasão", "Entrada", "Baús", "Teleporte e repouso"];
pub const HOUSE_RIGHT_ROWS: [&str; 8] = [
    "Mostrar o brasão aos membros",
    "Mostrar o brasão aos outros",
    "Membros entram sem código",
    "Ninguém de fora entra pelo código",
    "Membros abrem os baús sem código",
    "Baús proibidos aos de fora",
    "Membros se teleportam para a casa",
    "Repouso",
];
/// The sale of a house and of a paddock.
pub const SALE_PRICE: &str = "Preço";
pub fn house_sale_text(house: u32, price: i64) -> String {
    if price > 0 {
        format!("Casa {house} à venda por {price} kamas.")
    } else {
        format!("Casa {house} fora de venda. Digite um preço para vendê-la.")
    }
}
pub const PADDOCK_SALE_TEXT: &str = "Digite o preço de venda do cercado.";
/// The mount sheet and the stable.
pub const MOUNT_NAME: &str = "Nome";
pub const MOUNT_ENERGY: &str = "Energia";
pub const MOUNT_EXPERIENCE: &str = "Experiência";
pub const MOUNT_MATURITY: &str = "Maturidade";
pub const MOUNT_LOVE: &str = "Amor";
pub const MOUNT_SHARE: &str = "Experiência para a montaria";
pub const MOUNT_NONE: &str = "Nenhuma montaria";
/// The owner shown on a mount in a pen that has no owner.
pub const PEN_NO_OWNER: &str = "Sem dono";
pub const MOUNT_STABLE: &str = "Estábulo";
pub const MOUNT_PEN: &str = "Cercado";
pub const MOUNT_TO_PEN: &str = "Para o cercado";
pub const MOUNT_TO_STABLE: &str = "Para o estábulo";
pub const MOUNT_RIDE: &str = "Montar";
pub fn mount_level(n: u32) -> String {
    format!("Nível {n}")
}
pub fn mount_row(name: &str, level: u32) -> String {
    format!("{name} ({level})")
}
/// The zaap, zaapi and subway lists: the heads of the columns and the line under the list.
pub const WAYPOINT_HEAD_NAME: &str = "Destino";
pub const WAYPOINT_HEAD_COORD: &str = "Coord.";
pub const WAYPOINT_HEAD_COST: &str = "Preço";
pub const SUBWAY_TITLE: &str = "Prismas do seu lado";
pub const SUBWAY_FIGHTING: &str = "em luta";
pub fn waypoint_coordinates(x: i32, y: i32) -> String {
    format!("{x},{y}")
}
/// The pay zone: the title, the explanation and the button of the second dialog.
pub const PAY_ZONE_TITLE: &str = "Zona de assinantes";
pub const PAY_ZONE_CONTENT: &str =
    "Esta zona é reservada a quem tem assinatura. Sem ela, só é possível passar de um lado a outro.";
/// The market windows.
pub const MARKET_CATEGORY: &str = "Tipo";
pub const MARKET_MODELS: &str = "Objetos à venda";
pub const MARKET_SEARCH: &str = "Buscar";
pub const MARKET_GO_SELL: &str = "Vender";
pub const MARKET_GO_BUY: &str = "Comprar";
pub const MARKET_FIND_TITLE: &str = "Nome do objeto";
pub const MARKET_VIEW: &str = "Ver";
pub const MARKET_PUT: &str = "Pôr à venda";
pub const MARKET_TAKE: &str = "Retirar";
pub const MARKET_LOT: &str = "Lote";
pub const MARKET_PRICE: &str = "Preço";
pub const MARKET_NO_CATEGORY: &str = "Escolha um tipo";
pub fn market_lot(size: u8) -> String {
    format!("x{size}")
}
pub fn market_average(price: u64) -> String {
    format!("Preço médio: {price} kamas")
}
pub fn market_fee(fee: u64) -> String {
    format!("Taxa: {fee} kamas")
}
pub fn market_found(n: usize) -> String {
    format!("{n} objeto(s)")
}
pub fn market_listing(name: &str, quantity: u32, hours: u32) -> String {
    format!("{name} x{quantity} ({hours} h)")
}
/// The stand of a merchant and the own stand.
pub const STAND_BUY: &str = "Comprar";
pub const STAND_PUT: &str = "Pôr na banca";
pub const STAND_TAKE: &str = "Retirar";
pub const STAND_MODIFY: &str = "Mudar o preço";
pub const STAND_QUANTITY: &str = "Quantidade";
pub const STAND_PRICE: &str = "Preço";
pub fn stand_price(price: u64) -> String {
    format!("{price} kamas")
}
/// The strip of the group and the explorer of the world.
pub const MAP_EXPLORER_TITLE: &str = "Explorador do mundo";
pub fn map_explorer_here(x: i32, y: i32) -> String {
    format!("[{x}, {y}]")
}

// ----- questions, popups, cards, help and documents (`help_ui`)
pub const ASK_SEND: &str = "Enviar";
pub const ASK_IGNORE: &str = "Ignorar";
pub const ASK_DISCONNECT: &str = "Desconectar";
pub const ASK_CHANGE_CHARACTER: &str = "Trocar de personagem";
pub const ASK_QUIT: &str = "Sair do jogo";
pub const ASK_NO_KEY: &str = "Nenhuma";
pub const ASK_RESET: &str = "Padrão";
pub const ASK_HIDE_NEXT: &str = "Não mostrar de novo";
pub const ASK_SECRET_PROMPT: &str = "Responda à sua pergunta secreta:";
pub const ASK_NICKNAME_PROMPT: &str = "Escolha o apelido da sua conta:";
pub const ASK_SHORTCUT_PROMPT: &str = "Aperte a tecla do novo atalho:";
pub const ASK_BEGIN_TITLE: &str = "Bem-vindo";
pub const ASK_REPORT_TITLE: &str = "Denunciar a mensagem";
pub const ASK_LINK_WARNING: &str =
    "Você vai sair do jogo para abrir um endereço da internet. Só continue se confiar nele.";
pub fn ask_private_chat(name: &str) -> String {
    format!("Mensagem para {name}")
}
pub const QUANTITY_MIN: &str = "Mín.";
pub const QUANTITY_MAX: &str = "Máx.";
pub fn quantity_ask(item: &str) -> String {
    format!("Quantos de {item}?")
}
pub const KNOWLEDGE_TITLE: &str = "Base de conhecimento";
pub const KNOWLEDGE_SEARCH: &str = "Buscar";
pub const KNOWLEDGE_NONE: &str = "Nenhum artigo encontrado.";
pub fn knowledge_found(n: usize) -> String {
    format!("{n} artigo(s)")
}
pub const TIPS_TITLE: &str = "Dicas";
pub const TIPS_ON_START: &str = "Mostrar as dicas ao entrar";
pub const TIPS_NEXT: &str = ">";
pub const TIPS_PREVIOUS: &str = "<";
pub const TIPS_LEARN_MORE: &str = "Saiba mais";
pub const TIPS_EMPTY: &str = "Nenhuma dica.";
pub const TEMPORIS_WELCOME: &str = "Temporis: o servidor que recomeça do zero";
pub fn temporis_tempotons(n: u32) -> String {
    format!("{n} tempotons")
}
pub const TEMPORIS_MIN: &str = "0";
pub const TUTORIAL_STOP: &str = "Parar o tutorial";
pub const CINEMATIC_SKIP: &str = "Pular";
pub const CARDS_TITLE: &str = "Coleção de cartas";
pub const CARDS_FAMILIES: &str = "Famílias";
pub const CARDS_SEARCH: &str = "Ok";
pub const CARDS_RECYCLE: &str = "Reciclar";
pub const CARDS_RECYCLER_TITLE: &str = "Reciclagem de cartas";
pub const CARDS_UPGRADER_TITLE: &str = "Melhoria de cartas";
pub const CARDS_RESET: &str = "Limpar";
pub const CARDS_UPGRADE: &str = "Melhorar";
pub fn cards_owned(have: u32, total: u32) -> String {
    format!("{have}/{total}")
}
pub const BOOK_NO_PAGES: &str = "(sem páginas)";
pub fn book_page(n: usize) -> String {
    format!("{n}")
}
pub const TRACKER_TITLE: &str = "Missão em andamento";
pub const TRACKER_NONE: &str = "Nenhuma missão em andamento.";

// ---------------------------------------------------------------- the end of fight, the fights of the map, the conquest

pub const RESULT_NAME: &str = "Nome";
pub const RESULT_LEVEL: &str = "Nível";
pub const RESULT_XP: &str = "Experiência";
pub const RESULT_GUILD_XP: &str = "Guilda";
pub const RESULT_MOUNT_XP: &str = "Montaria";
pub const RESULT_KAMAS: &str = "Kamas";
pub const RESULT_ITEMS: &str = "Objetos";
pub const RESULT_HONOR: &str = "Honra";
pub const RESULT_GRADE: &str = "Grau";
pub const RESULT_DISHONOR: &str = "Desonra";
pub const RESULT_CLOSE: &str = "Fechar";
pub const GAME_OVER_CONTINUE: &str = "Continuar";

pub fn result_duration(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("Duração: {} min {} s", s / 60, s % 60)
}

pub fn result_challenges(met: usize, total: usize) -> String {
    format!("Desafios: {met} de {total} cumpridos")
}

/// The number won with its sign (`+120`), or nothing for zero.
pub fn result_gain(n: i64) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("{n:+}")
    }
}

pub const FIGHTS_TITLE: &str = "Lutas do mapa";
pub const FIGHTS_JOIN: &str = "Entrar";
pub const FIGHTS_FIRST_TEAM: &str = "Primeira equipe";
pub const FIGHTS_SECOND_TEAM: &str = "Segunda equipe";
pub const FIGHTS_EMPTY: &str = "Nenhuma luta neste mapa.";
pub const FIGHTS_PICK: &str = "Escolha uma luta na lista para ver quem está nela.";
pub const FIGHTS_BEGAN: &str = "em andamento";
pub const FIGHTS_PREPARING: &str = "em preparação";

pub fn fight_player(name: &str) -> String {
    name.to_owned()
}

pub const CONQUEST_TITLE: &str = "Conquista";
pub const CONQUEST_TAB_STATS: &str = "Estatísticas";
pub const CONQUEST_TAB_ZONES: &str = "Zonas";
pub const CONQUEST_TAB_JOIN: &str = "Participar";
pub const CONQUEST_SIDE_LABEL: &str = "Lado:";
pub const CONQUEST_GRADE_LABEL: &str = "Grau:";

pub const FIGHT_TOGGLE_TACTIC: &str = "Modo tático";
pub const FIGHT_TOGGLE_SPRITES: &str = "Esconder os personagens";

// ---------------------------------------------------------------- the rest of the screens (login parts, spells, buffs, tools)

/// The fixed texts of the screens of [`crate::rest_ui`]: screen, control, text.
pub const REST_LABELS: &[(&str, &str, &str)] = &[
    ("Register", "title", "Criar uma conta"),
    ("Register", "accept_label", "Aceito as condições de uso"),
    ("ServerList", "head1", "Procurar"),
    ("ServerList", "head2", "Servidores"),
    ("ServerList", "ok", "Entrar"),
    ("ServerList", "back", "Voltar"),
    ("ServerInfo", "title", "Servidor"),
    ("ServerInfo", "subtitle", "Informações"),
    ("AutoServer", "title", "Escolher o servidor automaticamente"),
    ("AutoServer", "l1", "O jogo escolhe o servidor menos cheio."),
    ("JoinFriend", "title", "Juntar-se a um amigo"),
    ("JoinFriend", "l1", "Nome do amigo"),
    ("Migration", "head", "Personagens a migrar"),
    ("Migration", "skip", "Pular"),
    ("Gifts", "title", "Presentes da conta"),
    ("Gifts", "items", "Presentes"),
    ("Gifts", "select", "Receber"),
    ("Gifts", "close", "Fechar"),
    ("Gifts", "head", "Escolha o personagem que recebe o presente"),
    ("SkinChoice", "ok", "Escolher"),
    ("ItemSelector", "select", "Escolher"),
    ("ItemSelector", "cancel", "Cancelar"),
    ("ItemSelector", "l1", "Objeto"),
    ("ItemSummoner", "select", "Invocar"),
    ("ItemSummoner", "cancel", "Cancelar"),
    ("ItemSummoner", "l1", "Objeto"),
    ("ItemUtility", "l1", "Receitas"),
    ("Mimibiote", "validate", "Associar"),
    ("Feed", "feed", "Alimentar"),
    ("Feed", "text", "Escolha o objeto que alimenta o companheiro."),
    ("Reward", "validate", "Escolher"),
    ("Reward", "l1", "Recompensa"),
    ("Reward", "l2", "Bônus"),
    ("SpellForget", "validate", "Esquecer"),
    ("SpellForget", "cancel", "Cancelar"),
    ("SpellForget", "head", "Feitiço"),
    ("SpellForget", "head2", "Nível"),
    ("SpellInfos", "tab_normal", "Normal"),
    ("SpellInfos", "tab_crit", "Crítico"),
    ("BuffInfos", "close2", "Fechar"),
    ("PlayerInfos", "title", "Efeitos"),
    ("Challenge", "ready", "Pronto"),
    ("Challenge", "waiting", "Aguardando"),
    ("EditPlayer", "validate", "Validar"),
    ("EditPlayer", "cancel", "Cancelar"),
    ("EditPlayer", "name", "Nome"),
    ("Report", "ok", "Enviar"),
    ("Report", "cancel", "Cancelar"),
    ("Report", "title", "Denunciar uma mensagem"),
    ("Monster", "select", "Escolher"),
    ("Monster", "cancel", "Cancelar"),
    ("Debug", "title", "Console"),
    ("Retry", "text", "Tentando de novo..."),
    ("Course", "title", "Caminho"),
    ("GameBegin", "title", "Boa aventura"),
    ("GameBegin", "ok", "Jogar"),
    ("UpgraderTriple", "title", "Melhoria de cartas"),
    ("MarketTriple", "title", "Mercado"),
];

/// The fixed text of a control of a screen of [`crate::rest_ui`], or nothing.
pub fn rest_label(screen: &str, key: &str) -> &'static str {
    REST_LABELS.iter().find(|(s, k, _)| *s == screen && *k == key).map_or("", |(_, _, t)| *t)
}

pub fn server_status_text(state: u8) -> &'static str {
    match state {
        1 => "Conectado",
        2 => "Salvando",
        _ => "Fora de linha",
    }
}

pub fn server_label(id: u16) -> String {
    format!("Servidor {id}")
}

pub fn server_completeness(percent: u32) -> String {
    format!("{percent}%")
}

pub fn queue_line(position: u32, size: u32) -> String {
    format!("Fila de espera: {position} de {size}")
}

pub const WAITING_PLAIN: &str = "Aguarde...";

pub fn map_coordinates(x: i32, y: i32) -> String {
    format!("[{x},{y}]")
}

pub fn spell_level_line(level: u8) -> String {
    format!("Nível {level}")
}

pub fn spell_ap(ap: i64) -> String {
    format!("{ap} PA")
}

pub fn buff_turns(turns: i64) -> String {
    format!("{turns} turnos")
}

pub fn gift_row(model: u32, quantity: u32) -> String {
    format!("{quantity} x objeto {model}")
}

pub fn feed_pick(name: &str) -> String {
    format!("Alimentar com: {name}")
}

pub fn challenge_seconds(s: u64) -> String {
    format!("{s} s")
}

pub fn migration_row(name: &str) -> String {
    name.to_owned()
}

// Console, lote 3 (spec 51 §10)

pub fn admin_all_fights_ended() -> &'static str {
    "Todos os combates não iniciados foram encerrados."
}

pub fn admin_capture_not_on() -> &'static str {
    "A captura de células não está ligada."
}

pub fn admin_capture_off() -> &'static str {
    "Captura de células desligada. Células:"
}

pub fn admin_capture_on() -> &'static str {
    "Captura de células ligada: ande pelas células."
}

pub fn admin_demorph_all() -> &'static str {
    "Todos os personagens voltaram à própria figura."
}

pub fn admin_emote_added(emote: u32, name: &str) -> String {
    format!("Emoticon {emote} dado a {name}.")
}

pub fn admin_extra_done() -> &'static str {
    "Fim da busca de monstros extras."
}

pub fn admin_extra_found(map: u32, monster: u32) -> String {
    format!("Mapa {map}: monstro extra {monster}.")
}

pub fn admin_fight_ended() -> &'static str {
    "O combate foi encerrado."
}

pub fn admin_fight_of_ended(name: &str) -> String {
    format!("O combate de {name} foi encerrado.")
}

pub fn admin_fight_type_needed() -> &'static str {
    "Informe o tipo de fim: 0 sem vencedor, 1 time vermelho, 2 time azul."
}

pub fn admin_fightpos_added(team: usize, cell: i32) -> String {
    format!("Célula {cell} adicionada ao time {team}.")
}

pub fn admin_fightpos_cleared() -> &'static str {
    "Todas as células de posicionamento do mapa foram apagadas."
}

pub fn admin_fightpos_heading() -> &'static str {
    "Células de posicionamento do mapa:"
}

pub fn admin_fightpos_none() -> &'static str {
    "O mapa não tem células de posicionamento."
}

pub fn admin_fightpos_removed(team: usize, cell: i32) -> String {
    format!("Célula {cell} removida do time {team}.")
}

pub fn admin_fightpos_team(team: usize, cells: &str) -> String {
    format!("Time {team}: {cells}")
}

pub fn admin_flood_refused() -> &'static str {
    "Este servidor não abre páginas no computador do jogador."
}

pub fn admin_full_morphed() -> &'static str {
    "Você assumiu a nova figura."
}

pub fn admin_ground_all_erased() -> &'static str {
    "Os objetos do chão de todos os mapas foram apagados."
}

pub fn admin_ground_erased() -> &'static str {
    "Os objetos do chão do mapa foram apagados."
}

pub fn admin_group_moved() -> &'static str {
    "Um grupo de monstros foi movido."
}

pub fn admin_invisible() -> &'static str {
    "Você está invisível."
}

pub fn admin_ip_account_banned(account: &str) -> String {
    format!("A conta {account} foi banida.")
}

pub fn admin_ip_args_invalid() -> &'static str {
    "Argumentos inválidos: informe o nome e os minutos."
}

pub fn admin_ip_banned(ip: &str) -> String {
    format!("O endereço {ip} foi banido.")
}

pub fn admin_ip_invalid() -> &'static str {
    "O endereço do personagem é desconhecido."
}

pub fn admin_ip_muted(ip: &str, minutes: i64) -> String {
    format!("Os jogadores do endereço {ip} foram silenciados por {minutes} minutos.")
}

pub fn admin_ip_needed() -> &'static str {
    "Informe o endereço."
}

pub fn admin_ip_none() -> &'static str {
    "O endereço do personagem é desconhecido."
}

pub fn admin_ip_player_missing() -> &'static str {
    "O jogador não foi encontrado ou o tempo é inválido."
}

pub fn admin_ip_unbanned() -> &'static str {
    "O banimento do endereço foi retirado."
}

pub fn admin_ip_unmuted(ip: &str) -> String {
    format!("Os jogadores do endereço {ip} podem falar de novo.")
}

pub fn admin_kicked_from_fight(name: &str) -> String {
    format!("{name} foi retirado do combate.")
}

pub fn admin_map_fights_cleaned() -> &'static str {
    "Os combates do mapa foram limpos."
}

pub fn admin_morph_invalid() -> &'static str {
    "A figura é inválida."
}

pub fn admin_morph_original(name: &str) -> String {
    format!("{name} voltou à própria figura.")
}

pub fn admin_morphed(name: &str) -> String {
    format!("{name} mudou de figura.")
}

pub fn admin_mount_heading() -> &'static str {
    "Objetos da montaria:"
}

pub fn admin_not_in_fight() -> &'static str {
    "O personagem não está em combate."
}

pub fn admin_not_in_fight_stuck() -> &'static str {
    "O personagem não está em combate."
}

pub fn admin_npc_added() -> &'static str {
    "O NPC foi colocado no mapa."
}

pub fn admin_npc_guid_invalid() -> &'static str {
    "O número do NPC é inválido."
}

pub fn admin_npc_invalid() -> &'static str {
    "O modelo de NPC é inválido."
}

pub fn admin_npc_item_added() -> &'static str {
    "O objeto foi posto à venda."
}

pub fn admin_npc_item_removed() -> &'static str {
    "O objeto saiu da venda."
}

pub fn admin_npc_removed() -> &'static str {
    "O NPC foi removido."
}

pub fn admin_param_invalid() -> &'static str {
    "Os parâmetros são inválidos."
}

pub fn admin_park_cells(count: usize) -> String {
    format!("{count} células guardadas no cercado.")
}

pub fn admin_park_missing() -> &'static str {
    "O mapa não tem cercado."
}

pub fn admin_park_mount_cell(cell: i32) -> String {
    format!("A célula {cell} é a das montarias.")
}

pub fn admin_pet_missing() -> &'static str {
    "O animal não foi encontrado."
}

pub fn admin_pet_revived() -> &'static str {
    "O animal foi ressuscitado."
}

pub fn admin_place_not_saved() -> &'static str {
    "Nenhum lugar foi guardado."
}

pub fn admin_place_saved(map: u32, cell: i32) -> String {
    format!("Lugar guardado: mapa {map}, célula {cell}.")
}

pub fn admin_return_tp() -> &'static str {
    "Os jogadores voltaram ao lugar de origem."
}

pub fn admin_schema_added(number: u32) -> String {
    format!("Esquema {number} criado.")
}

pub fn admin_schema_applied(number: u32) -> String {
    format!("O esquema {number} foi aplicado ao mapa.")
}

pub fn admin_schema_cleaned(count: usize) -> String {
    format!("{count} mapas perderam suas células.")
}

pub fn admin_schema_fits(fits: bool) -> &'static str {
    if fits {
        "O esquema cabe no mapa."
    } else {
        "O esquema não cabe no mapa."
    }
}

pub fn admin_schema_have(number: Option<u32>) -> String {
    match number {
        Some(n) => format!("O mapa usa o esquema {n}."),
        None => "O mapa não tem esquema.".to_owned(),
    }
}

pub fn admin_schema_missing() -> &'static str {
    "O esquema não existe."
}

pub fn admin_schema_random(count: usize) -> String {
    format!("{count} mapas receberam um esquema.")
}

pub fn admin_schema_removed(number: u32) -> String {
    format!("O esquema {number} foi removido.")
}

pub fn admin_schema_replaced(from: u32, to: u32, count: usize) -> String {
    format!("O esquema {from} virou {to} em {count} mapas.")
}

pub fn admin_schema_row(number: u32, blue: &str, red: &str) -> String {
    format!("Esquema {number}: time 0 [{blue}] time 1 [{red}]")
}

pub fn admin_schemas_none() -> &'static str {
    "Não há esquemas."
}

pub fn admin_size_invalid() -> &'static str {
    "O tamanho é inválido."
}

pub fn admin_size_set(name: &str) -> String {
    format!("O tamanho de {name} foi mudado.")
}

pub fn admin_spawned() -> &'static str {
    "O grupo de monstros foi criado."
}

pub fn admin_spawns_refreshed() -> &'static str {
    "Os grupos do mapa foram renovados."
}

pub fn admin_spell_learned(spell: u32, name: &str) -> String {
    format!("{name} aprendeu o feitiço {spell}.")
}

pub fn admin_subarea_group_set(subarea: u32, placed: usize) -> String {
    format!("Grupo posto na sub-área {subarea}: {placed} mapas.")
}

pub fn admin_subarea_limits_set(subarea: u32, limits: [i32; 4]) -> String {
    format!("Sub-área {subarea}: limites {limits:?}.")
}

pub fn admin_subarea_unknown() -> &'static str {
    "A sub-área do mapa é desconhecida."
}

pub fn admin_title_set(name: &str) -> String {
    format!("O título de {name} foi mudado.")
}

pub fn admin_trigger_added() -> &'static str {
    "O gatilho foi criado."
}

pub fn admin_trigger_dest_invalid() -> &'static str {
    "O destino do gatilho é inválido: use mapa,célula."
}

pub fn admin_trigger_missing() -> &'static str {
    "A célula não tem gatilho."
}

pub fn admin_trigger_removed() -> &'static str {
    "O gatilho foi removido."
}

pub fn admin_unfull_morphed(name: &str) -> String {
    format!("{name} voltou à própria figura.")
}

pub fn admin_visible() -> &'static str {
    "Você está visível."
}

pub fn admin_value_invalid() -> &'static str {
    "O valor é inválido."
}

// Console e comandos de jogador, lote 4 (spec 51 §11)

pub fn admin_area(subarea: i64, area: i64, super_area: i64) -> String {
    format!("Sub-área: {subarea}\nÁrea: {area}\nSuper-área: {super_area}")
}

pub fn admin_item_types(types: &str, count: usize, models: &str) -> String {
    format!("Tipos {types}: {count} modelo(s) de equipamento entre os níveis 2 e 50: {models}")
}

pub fn admin_monster_levels(line: &str) -> String {
    line.to_owned()
}

pub fn player_master_disabled() -> &'static str {
    "O modo mestre foi desativado."
}

pub fn player_master_not_following(master: &str) -> String {
    format!("Você não segue mais {master}.")
}

pub fn player_master_following(master: &str) -> String {
    format!("Você segue {master}.")
}

pub fn player_master_you() -> &'static str {
    "Você é o mestre do grupo."
}

pub fn player_master_unavailable() -> &'static str {
    "O personagem não está disponível."
}

pub fn player_master_not_in_group(name: &str) -> String {
    format!("{name} não está no seu grupo.")
}

pub fn player_pass_toggled(on: bool) -> &'static str {
    if on {
        "Você passa os turnos dos combates."
    } else {
        "Você joga os seus turnos."
    }
}

pub fn player_interval_error() -> &'static str {
    "Intervalo inválido: use um número de 1 a 29 que nenhum outro membro use."
}

pub fn player_interval_set(seconds: u8) -> String {
    format!("O seu intervalo é de {seconds} segundo(s).")
}

pub fn player_event_full(name: &str) -> String {
    format!("O evento {name} está lotado.")
}

pub fn player_event_left(name: &str) -> String {
    format!("Você desistiu do evento {name}.")
}

pub fn player_event_same_network() -> &'static str {
    "Alguém da sua rede já está inscrito no evento."
}

pub fn player_event_joined(name: &str) -> String {
    format!("Você se inscreveu no evento {name}.")
}

pub fn player_event_missing(missing: usize) -> String {
    format!("Faltam {missing} jogador(es) para o evento começar.")
}

pub fn player_event_started(name: &str) -> String {
    format!("O evento {name} já começou.")
}

pub fn player_auction_waiting(count: usize) -> String {
    format!("Há {count} leilão(ões) na fila.")
}

pub fn player_auction_price() -> &'static str {
    "O preço deve ficar entre 10 e 1.000.000 de kamas."
}

pub fn player_auction_too_many() -> &'static str {
    "Você já tem 3 objetos na fila de leilões."
}

pub fn player_auction_confirm(price: u32) -> String {
    format!("Preço fixado em {price} kamas: confirme a troca para pôr o objeto na fila.")
}

// ------------------------------------------------------------ the tabs of the guild window

pub const GUILD_ACTION_RAISE: &str = "Aumentar";
pub const GUILD_ACTION_REMOVE: &str = "Retirar";
pub const GUILD_ACTION_GO: &str = "Ir";

pub fn guild_boost_points(points: u32) -> String {
    format!("Pontos de bônus: {points}")
}

pub fn guild_boost_collectors(placed: u32, allowed: u32) -> String {
    format!("Coletores: {placed} de {allowed}")
}

pub fn guild_boost_pods(value: u32) -> String {
    format!("Peso transportável do coletor: {value}")
}

pub fn guild_boost_prospecting(value: u32) -> String {
    format!("Prospecção do coletor: {value}")
}

pub fn guild_boost_wisdom(value: u32) -> String {
    format!("Sabedoria do coletor: {value}")
}

pub const GUILD_NO_BOOSTS: &str = "Os bônus da guilda ainda não chegaram.";
pub const GUILD_NO_COLLECTORS: &str = "A guilda não tem coletores.";
pub const GUILD_NO_PADDOCKS: &str = "A guilda não tem cercados.";
pub const GUILD_NO_HOUSES: &str = "A guilda não tem casas.";

pub fn guild_collector_row(placed_by: &str, map: &str, x: i32, y: i32) -> String {
    format!("{placed_by}: mapa {map} [{x},{y}]")
}

pub fn guild_paddock_row(map: u32, mounts: u32, capacity: u32) -> String {
    format!("Cercado do mapa {map}: {mounts} de {capacity}")
}

// ------------------------------------------------------------ the account questions

/// The question that asks the answer to the secret question before a character of high level is erased.
pub const ASK_SECRET_DELETE: &str = "Responda à pergunta secreta para apagar o personagem.";

/// The file where the client keeps the equipment sets and the custom keys could not be written.
pub fn store_error(e: &dyn std::fmt::Display) -> String {
    format!("Não foi possível guardar os jogos de equipamento e os atalhos: {e}")
}
