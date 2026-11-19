//! Ida e volta das mensagens tipadas, com textos de protocolo montados à mão (dados sintéticos).

use retro_protocolo::caminho::Caminho;
use retro_protocolo::ids::*;
use retro_protocolo::servidor::{EstadoDeServidor, PersonagemEscolhido, RecusaDeCriacao, ResumoDePersonagem};
use retro_protocolo::{FaseDoCliente, MensagemDoCliente as C, MensagemDoServidor as S};

fn volta_servidor(texto: &str) -> S {
    let m = S::ler(texto).unwrap_or_else(|e| panic!("{texto}: {e}"));
    assert_eq!(m.escrever(), texto, "escrever(ler(x)) != x");
    assert_eq!(S::ler(&m.escrever()).unwrap(), m);
    m
}

#[test]
fn login_do_servidor() {
    assert_eq!(
        volta_servidor("HCqwertyuiopasdfghjklzxcvbnmqwert"),
        S::ChaveDeLogin("qwertyuiopasdfghjklzxcvbnmqwert".into())
    );
    assert_eq!(volta_servidor("AlK1"), S::ContaAceita { moderador: true });
    assert_eq!(volta_servidor("AlEf"), S::ContaRecusada { motivo: 'f', detalhe: String::new() });
    assert_eq!(volta_servidor("AlEk1|2|3"), S::ContaRecusada { motivo: 'k', detalhe: "1|2|3".into() });
    assert_eq!(volta_servidor("Adfulano"), S::Apelido("fulano".into()));
    assert_eq!(volta_servidor("Ac0"), S::Comunidade(0));
    assert_eq!(
        volta_servidor("AH601;1;110;1|602;0;110;0"),
        S::EstadosDosServidores(vec![
            EstadoDeServidor { id: IdServidor(601), estado: 1, completude: 110, pode_entrar: true },
            EstadoDeServidor { id: IdServidor(602), estado: 0, completude: 110, pode_entrar: false },
        ])
    );
    assert_eq!(volta_servidor("AQpergunta+secreta"), S::PerguntaSecreta("pergunta+secreta".into()));
    assert_eq!(
        volta_servidor("Af0|0|0|1|-1"),
        S::Fila(vec!["0".into(), "0".into(), "0".into(), "1".into(), "-1".into()])
    );
    assert_eq!(
        volta_servidor("AxK31536000000|601,2"),
        S::ServidoresDaConta { assinatura_ms: 31536000000, servidores: vec![(IdServidor(601), 2)] }
    );
    assert_eq!(volta_servidor("AxK0"), S::ServidoresDaConta { assinatura_ms: 0, servidores: vec![] });
    assert_eq!(
        volta_servidor("AYK127.0.0.1:5555;b1lh3t3"),
        S::EnderecoDoJogo { host: "127.0.0.1".into(), porta: 5555, bilhete: Bilhete("b1lh3t3".into()) }
    );
    assert_eq!(volta_servidor("AXEd"), S::ServidorRecusado("d".into()));
}

#[test]
fn personagens_do_servidor() {
    assert_eq!(volta_servidor("HG"), S::BoasVindasDoJogo);
    assert_eq!(volta_servidor("ATK0"), S::BilheteAceito("0".into()));
    assert_eq!(volta_servidor("ATE"), S::BilheteRecusado);
    assert_eq!(volta_servidor("AV0"), S::VersaoRegional("0".into()));
    assert_eq!(volta_servidor("ALK86400000|0"), S::ListaDePersonagens { assinatura_ms: 86400000, personagens: vec![] });
    let lista =
        volta_servidor("ALK86400000|2|7;Teste;1;80;-1;ff00aa;-1;,,,,;0;601;0|9;Outro;200;91;1;2;3;a,b;1;601;1;4");
    match lista {
        S::ListaDePersonagens { personagens, .. } => {
            assert_eq!(
                personagens[0],
                ResumoDePersonagem {
                    id: IdPersonagem(7),
                    nome: "Teste".into(),
                    nivel: 1,
                    figura: IdFigura(80),
                    cores: [Cor(None), Cor(Some(0xff00aa)), Cor(None)],
                    equipamento: ",,,,".into(),
                    vendedor: false,
                    servidor: IdServidor(601),
                    resto: vec!["0".into()],
                }
            );
            assert_eq!(personagens[1].resto, vec!["1".to_string(), "4".to_string()]);
        }
        outro => panic!("{outro:?}"),
    }
    assert_eq!(volta_servidor("AAK"), S::CriacaoAceita);
    assert_eq!(volta_servidor("AAEa"), S::CriacaoRecusada(RecusaDeCriacao::NomeExiste));
    assert_eq!(volta_servidor("AAEF"), S::CriacaoRecusada(RecusaDeCriacao::Falhou));
    assert_eq!(
        volta_servidor("ASK|7|Teste|1|8|0|80|-1|ff00aa|-1|"),
        S::PersonagemEscolhido(PersonagemEscolhido {
            id: IdPersonagem(7),
            nome: "Teste".into(),
            nivel: 1,
            classe: 8,
            sexo: 0,
            figura: IdFigura(80),
            cores: [Cor(None), Cor(Some(0xff00aa)), Cor(None)],
            inventario: String::new(),
        })
    );
    assert_eq!(volta_servidor("ASE"), S::EscolhaRecusada);
}

#[test]
fn mapa_e_movimento_do_servidor() {
    assert_eq!(volta_servidor("GCK|1|Teste"), S::JogoCriado { estado: 1, nome: "Teste".into() });
    assert_eq!(
        volta_servidor("GDM|10354|0706131721|4a6f"),
        S::DadosDoMapa {
            mapa: IdMapa(10354),
            data: DataDoMapa("0706131721".into()),
            chave: ChaveDeMapa("4a6f".into())
        }
    );
    assert_eq!(volta_servidor("GDK"), S::MapaCompleto);
    assert_eq!(
        volta_servidor("GA0;1;7;aeSbeT"),
        S::Movimento { acao: 0, ator: 7, caminho: Caminho::ler("aeSbeT").unwrap() }
    );
    assert_eq!(volta_servidor("GA;0"), S::AcaoRecusada);
    assert_eq!(volta_servidor("GA;2;7;"), S::AcaoDeJogo { acao: None, tipo: 2, campos: vec!["7".into(), "".into()] });
    assert_eq!(
        volta_servidor("GM|+300;1;0;7;Teste;8;80^100;0"),
        S::AtoresDoMapa(vec!["+300;1;0;7;Teste;8;80^100;0".into()])
    );
    assert_eq!(volta_servidor("BN"), S::Nada);
    assert_eq!(volta_servidor("Im189"), S::Informacao("189".into()));
}

#[test]
fn desconhecidas_ficam_cruas() {
    for t in ["XYZ", "GAS7", "fC0", "cC+*#$p%i:?!", "Ow0|1000"] {
        assert_eq!(volta_servidor(t), S::Desconhecida(t.into()));
    }
}

#[test]
fn malformadas_dao_erro_e_podem_virar_cruas() {
    for t in ["GDM|x|y", "AYKsemporta;b", "ALK1|2|1;a;b", "AxKabc"] {
        assert!(S::ler(t).is_err(), "{t}");
        assert_eq!(S::ler_ou_cru(t), S::Desconhecida(t.into()));
    }
}

fn volta_cliente(texto: &str, fase: FaseDoCliente) -> C {
    let m = C::ler(texto, fase).unwrap_or_else(|e| panic!("{texto}: {e}"));
    assert_eq!(m.escrever(), texto);
    m
}

#[test]
fn cliente_login() {
    assert_eq!(volta_cliente("1.39.8", FaseDoCliente::EsperandoVersao), C::Versao("1.39.8".into()));
    assert_eq!(volta_cliente("tester", FaseDoCliente::EsperandoConta), C::Conta("tester".into()));
    assert_eq!(volta_cliente("#1LIab", FaseDoCliente::EsperandoConta), C::Senha("#1LIab".into()));
    assert_eq!(volta_cliente("Af", FaseDoCliente::Normal), C::PedirFila);
    assert_eq!(volta_cliente("Ax", FaseDoCliente::Normal), C::PedirServidores);
    assert_eq!(volta_cliente("AX601", FaseDoCliente::Normal), C::EscolherServidor(IdServidor(601)));
}

#[test]
fn cliente_jogo() {
    let n = FaseDoCliente::Normal;
    assert_eq!(volta_cliente("ATb1lh3t3", n), C::EntregarBilhete(Bilhete("b1lh3t3".into())));
    assert_eq!(volta_cliente("AV", n), C::PedirVersaoRegional);
    assert_eq!(volta_cliente("AL", n), C::PedirPersonagens);
    assert_eq!(
        volta_cliente("AATeste|8|1|-1|16711680|-1", n),
        C::CriarPersonagem {
            nome: "Teste".into(),
            classe: IdClasse(8),
            sexo: Sexo::Feminino,
            cores: [Cor(None), Cor(Some(0xff0000)), Cor(None)],
        }
    );
    assert_eq!(volta_cliente("AS7", n), C::EscolherPersonagem(IdPersonagem(7)));
    assert_eq!(volta_cliente("GC1", n), C::CriarJogo(1));
    assert_eq!(volta_cliente("GI", n), C::PedirConteudoDoMapa);
    assert_eq!(volta_cliente("GA001beT", n), C::PedirMovimento(Caminho::ler("beT").unwrap()));
    assert_eq!(volta_cliente("GKK0", n), C::AcaoTerminada(0));
    assert_eq!(volta_cliente("GKE0|300", n), C::AcaoInterrompida { acao: 0, celula: IdCelula(300) });
    assert_eq!(volta_cliente("ping", n), C::Ping);
    assert_eq!(volta_cliente("BD", n), C::Desconhecida("BD".into()));
    assert!(C::ler("AAsó|8|0", n).is_err());
    assert!(C::ler("AATeste|8|2|-1|-1|-1", n).is_err());
}
