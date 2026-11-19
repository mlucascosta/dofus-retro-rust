//! O cliente sem tela contra o servidor falso: caminho feliz e recusas.

mod comum;

use cliente_sem_tela::{provar, ErroDoCliente, Opcoes};
use comum::{Config, ServidorFalso};
use retro_dados::mapa::{self, CamposDaCelula, Celula};
use retro_dados::swf::escrita::{codigo_de_variaveis, montar_swf, Literal as L};
use retro_dados::swf::BLOCO_CODIGO;
use std::path::PathBuf;
use std::time::Duration;

fn opcoes(porta: u16, cfg: &Config) -> Opcoes {
    Opcoes {
        login: format!("127.0.0.1:{porta}"),
        conta: cfg.conta.clone(),
        senha: cfg.senha.clone(),
        nome: "Provador".into(),
        espera_entre_tentativas: Duration::from_millis(10),
        espera_antes_do_jogo: Duration::from_millis(10),
        tempo_limite: Duration::from_secs(10),
        ..Opcoes::default()
    }
}

#[test]
fn cria_o_personagem_e_entra_no_mapa() {
    let cfg = Config::default();
    let srv = ServidorFalso::ligar(cfg.clone());
    let mut saida = Vec::new();
    let r = provar(&opcoes(srv.porta_login, &cfg), &mut saida).unwrap();
    let texto = String::from_utf8(saida).unwrap();
    assert_eq!(r.passos.len(), 7, "{texto}");
    assert!(texto.contains("personagem \"Provador\" criado na classe 8"), "{texto}");
    assert!(texto.contains("entrou no mapa 777"), "{texto}");
    assert_eq!((r.personagem, r.mapa), (Some(200), Some(777)));
    let recebidas = srv.desligar();
    assert!(recebidas.contains(&"jogo:AAProvador|8|0|-1|-1|-1".to_string()), "{recebidas:?}");
    assert_eq!(recebidas.iter().filter(|l| *l == "login:AX601").count(), 2, "uma recusa d e uma nova tentativa");
}

#[test]
fn usa_o_personagem_que_ja_existe() {
    let cfg =
        Config { existentes: vec!["Outro".into(), "Provador".into()], indisponivel_vezes: 0, ..Config::default() };
    let srv = ServidorFalso::ligar(cfg.clone());
    let mut saida = Vec::new();
    let r = provar(&opcoes(srv.porta_login, &cfg), &mut saida).unwrap();
    assert!(String::from_utf8_lossy(&saida).contains("já existia"));
    assert_eq!(r.personagem, Some(101));
    assert!(!srv.desligar().iter().any(|l| l.starts_with("jogo:AA")));
}

#[test]
fn senha_errada_para_no_login() {
    let cfg = Config::default();
    let srv = ServidorFalso::ligar(cfg.clone());
    let mut o = opcoes(srv.porta_login, &cfg);
    o.senha = "errada".into();
    let e = provar(&o, &mut Vec::new()).unwrap_err();
    assert!(matches!(&e, ErroDoCliente::Recusado(m) if m.contains("AlEf")), "{e}");
    srv.desligar();
}

#[test]
fn criacao_recusada_vira_erro() {
    let cfg = Config { recusar_criacao: true, indisponivel_vezes: 0, ..Config::default() };
    let srv = ServidorFalso::ligar(cfg.clone());
    let e = provar(&opcoes(srv.porta_login, &cfg), &mut Vec::new()).unwrap_err();
    assert!(matches!(&e, ErroDoCliente::Recusado(m) if m.contains("Falhou")), "{e}");
    srv.desligar();
}

fn pasta_temporaria(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("cliente-sem-tela-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("data/maps")).unwrap();
    p
}

/// Grava um arquivo de mapa sintético cifrado com a chave que o servidor falso manda.
fn gravar_mapa(pasta: &std::path::Path, cfg: &Config) {
    let (id, data, chave) = &cfg.mapa;
    let celulas: String = (0..(5 * 4 + 4 * 3))
        .map(|i| {
            Celula::montar(&CamposDaCelula {
                ativa: true,
                movimento: if i % 2 == 0 { 4 } else { 0 },
                altura: 7,
                ..Default::default()
            })
            .texto()
        })
        .collect();
    let cod = codigo_de_variaveis(&[
        ("id", L::Inteiro(*id as i32)),
        ("width", L::Inteiro(5)),
        ("height", L::Inteiro(4)),
        ("mapData", L::Texto(mapa::cifrar(&celulas, chave).unwrap())),
    ]);
    std::fs::write(pasta.join(format!("data/maps/{id}_{data}X.swf")), montar_swf(6, true, &[(BLOCO_CODIGO, cod)]))
        .unwrap();
}

#[test]
fn decifra_o_arquivo_do_mapa_com_a_chave_recebida() {
    let cfg = Config::default();
    let pasta = pasta_temporaria("mapa");
    gravar_mapa(&pasta, &cfg);
    let srv = ServidorFalso::ligar(cfg.clone());
    let mut o = opcoes(srv.porta_login, &cfg);
    o.pasta_do_cliente = Some(pasta.clone());
    let mut saida = Vec::new();
    let r = provar(&o, &mut saida).unwrap();
    let texto = String::from_utf8(saida).unwrap();
    assert_eq!(r.celulas, Some(32), "{texto}");
    assert!(texto.contains("5x4, 32 células, 16 andáveis"), "{texto}");
    srv.desligar();
    std::fs::remove_dir_all(pasta).unwrap();
}

#[test]
fn binario_sai_com_0_e_com_1() {
    let exe = env!("CARGO_BIN_EXE_cliente-sem-tela");
    let cfg = Config::default();
    let srv = ServidorFalso::ligar(cfg.clone());
    let porta = srv.porta_login.to_string();
    let base = ["--login", &format!("127.0.0.1:{porta}"), "--conta", "conta", "--espera", "0.01", "--tempo", "10"];
    let ok = std::process::Command::new(exe).args(base).args(["--senha", "segredo"]).output().unwrap();
    let texto = String::from_utf8_lossy(&ok.stdout);
    assert_eq!(ok.status.code(), Some(0), "{texto}");
    assert!(texto.contains("PROVA: 7 passos, todos passaram"), "{texto}");
    srv.desligar();

    let srv = ServidorFalso::ligar(cfg);
    let base = ["--login", &format!("127.0.0.1:{}", srv.porta_login), "--conta", "conta", "--espera", "0.01"];
    let falha = std::process::Command::new(exe).args(base).args(["--senha", "x"]).output().unwrap();
    assert_eq!(falha.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&falha.stdout).contains("FALHOU"));
    srv.desligar();

    let invalido = std::process::Command::new(exe).args(["--classe", "abc"]).output().unwrap();
    assert_eq!(invalido.status.code(), Some(2));
}
