use retro_protocolo::quadro::{quadro_do_cliente, quadro_do_servidor, LeitorDeQuadros, Sentido};
use retro_protocolo::ErroDeProtocolo;

#[test]
fn servidor_um_pacote_por_zero() {
    let mut l = LeitorDeQuadros::new(Sentido::DoServidor);
    let mut bytes = quadro_do_servidor("HCabc");
    bytes.extend(quadro_do_servidor("AlK0"));
    l.alimentar(&bytes).unwrap();
    assert_eq!(l.proxima().as_deref(), Some("HCabc"));
    assert_eq!(l.proxima().as_deref(), Some("AlK0"));
    assert_eq!(l.proxima(), None);
}

#[test]
fn pacote_partido_em_qualquer_ponto() {
    let mut tudo = quadro_do_servidor("GDM|10354|0706131721|6a3f");
    tudo.extend(quadro_do_servidor("GDK"));
    for corte in 0..tudo.len() {
        let mut l = LeitorDeQuadros::new(Sentido::DoServidor);
        l.alimentar(&tudo[..corte]).unwrap();
        l.alimentar(&tudo[corte..]).unwrap();
        assert_eq!(l.proxima().as_deref(), Some("GDM|10354|0706131721|6a3f"), "corte em {corte}");
        assert_eq!(l.proxima().as_deref(), Some("GDK"));
    }
}

#[test]
fn byte_a_byte_com_acento_partido() {
    // "é" e "ù" têm dois bytes em UTF-8; chegam separados
    let tudo = quadro_do_servidor("Imécole ùnica");
    let mut l = LeitorDeQuadros::new(Sentido::DoServidor);
    for b in &tudo {
        l.alimentar(std::slice::from_ref(b)).unwrap();
    }
    assert_eq!(l.proxima().as_deref(), Some("Imécole ùnica"));
}

#[test]
fn utf8_invalido_nao_derruba() {
    let mut l = LeitorDeQuadros::new(Sentido::DoServidor);
    l.alimentar(b"Im\xff\xfe\0").unwrap();
    assert_eq!(l.proxima().as_deref(), Some("Im\u{fffd}\u{fffd}"));
}

#[test]
fn cliente_varias_linhas_num_pacote() {
    let mut l = LeitorDeQuadros::new(Sentido::DoCliente);
    l.alimentar(&quadro_do_cliente(&["tester", "#1abcd"])).unwrap();
    l.alimentar(&quadro_do_cliente(&["Af"])).unwrap();
    assert_eq!(l.proxima().as_deref(), Some("tester"));
    assert_eq!(l.proxima().as_deref(), Some("#1abcd"));
    assert_eq!(l.proxima().as_deref(), Some("Af"));
    assert_eq!(l.proxima(), None);
}

#[test]
fn cliente_quadro_tem_quebra_e_zero() {
    assert_eq!(quadro_do_cliente(&["1.39.8"]), b"1.39.8\n\0");
}

#[test]
fn limite_de_tamanho() {
    let mut l = LeitorDeQuadros::com_limite(Sentido::DoServidor, 8);
    assert!(matches!(l.alimentar(b"0123456789"), Err(ErroDeProtocolo::QuadroGrandeDemais { limite: 8 })));
    l.alimentar(b"ok\0").unwrap();
    assert_eq!(l.proxima().as_deref(), Some("ok"));
}
