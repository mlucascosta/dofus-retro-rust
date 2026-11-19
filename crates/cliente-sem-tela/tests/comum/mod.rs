//! Servidor falso de login e de jogo, para testar o cliente sem o servidor de verdade.
//! Responde a sequência conhecida do protocolo, com dados sintéticos, e confere o que o cliente manda.

use retro_protocolo::ids::*;
use retro_protocolo::quadro::{quadro_do_servidor, LeitorDeQuadros, Sentido};
use retro_protocolo::servidor::{EstadoDeServidor, PersonagemEscolhido, RecusaDeCriacao, ResumoDePersonagem};
use retro_protocolo::{cifra, FaseDoCliente, MensagemDoCliente as C, MensagemDoServidor as S};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const CHAVE_LOGIN: &str = "abcdefghijklmnopqrstuvwxyzABCDEF";
pub const BILHETE: &str = "bilhete-sintetico-1";

#[derive(Clone)]
pub struct Config {
    pub conta: String,
    pub senha: String,
    /// Personagens que já existem na conta.
    pub existentes: Vec<String>,
    /// Quantas vezes responder "servidor indisponível" antes de liberar.
    pub indisponivel_vezes: u32,
    pub recusar_criacao: bool,
    pub mapa: (u32, String, String),
}

impl Default for Config {
    fn default() -> Self {
        Config {
            conta: "conta".into(),
            senha: "segredo".into(),
            existentes: vec![],
            indisponivel_vezes: 1,
            recusar_criacao: false,
            mapa: (777, "0101010101".into(), "4b2531243a7e".into()),
        }
    }
}

pub struct ServidorFalso {
    pub porta_login: u16,
    /// Linhas recebidas do cliente, na ordem, prefixadas com "login:" ou "jogo:".
    pub recebidas: Arc<Mutex<Vec<String>>>,
    fios: Vec<JoinHandle<()>>,
}

struct Ponta {
    fio: TcpStream,
    leitor: LeitorDeQuadros,
    nome: &'static str,
    recebidas: Arc<Mutex<Vec<String>>>,
}

impl Ponta {
    fn manda(&mut self, m: &S) {
        let _ = self.fio.write_all(&quadro_do_servidor(&m.escrever()));
    }
    fn linha(&mut self) -> Option<String> {
        let mut buf = [0u8; 4096];
        loop {
            if let Some(l) = self.leitor.proxima() {
                self.recebidas.lock().unwrap().push(format!("{}:{l}", self.nome));
                return Some(l);
            }
            match self.fio.read(&mut buf) {
                Ok(0) | Err(_) => return None,
                Ok(n) => self.leitor.alimentar(&buf[..n]).ok()?,
            }
        }
    }
}

fn aceitar(l: &TcpListener, nome: &'static str, recebidas: &Arc<Mutex<Vec<String>>>) -> Option<Ponta> {
    let (fio, _) = l.accept().ok()?;
    fio.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
    Some(Ponta { fio, leitor: LeitorDeQuadros::new(Sentido::DoCliente), nome, recebidas: recebidas.clone() })
}

impl ServidorFalso {
    pub fn ligar(cfg: Config) -> Self {
        let login = TcpListener::bind("127.0.0.1:0").unwrap();
        let jogo = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta_login = login.local_addr().unwrap().port();
        let porta_jogo = jogo.local_addr().unwrap().port();
        let recebidas = Arc::new(Mutex::new(Vec::new()));
        let (r1, r2, c1, c2) = (recebidas.clone(), recebidas.clone(), cfg.clone(), cfg);
        let f1 = std::thread::spawn(move || {
            if let Some(p) = aceitar(&login, "login", &r1) {
                lado_login(p, &c1, porta_jogo);
            }
        });
        let f2 = std::thread::spawn(move || {
            if let Some(p) = aceitar(&jogo, "jogo", &r2) {
                lado_jogo(p, &c2);
            }
        });
        ServidorFalso { porta_login, recebidas, fios: vec![f1, f2] }
    }

    pub fn desligar(self) -> Vec<String> {
        // se o cliente parou antes do jogo, o fio do jogo fica esperando conexão: é solto, não esperado
        for f in self.fios {
            if f.is_finished() {
                let _ = f.join();
            }
        }
        let v = self.recebidas.lock().unwrap().clone();
        v
    }
}

fn lado_login(mut p: Ponta, cfg: &Config, porta_jogo: u16) {
    p.manda(&S::ChaveDeLogin(CHAVE_LOGIN.into()));
    let versao = p.linha().unwrap_or_default();
    assert_eq!(C::ler(&versao, FaseDoCliente::EsperandoVersao).unwrap(), C::Versao("1.39.8".into()));
    let conta = p.linha().unwrap_or_default();
    let senha = p.linha().unwrap_or_default();
    let C::Conta(conta) = C::ler(&conta, FaseDoCliente::EsperandoConta).unwrap() else { panic!("esperava a conta") };
    let C::Senha(senha) = C::ler(&senha, FaseDoCliente::EsperandoConta).unwrap() else { panic!("esperava a senha") };
    let aceita = conta == cfg.conta && cifra::decifrar_senha(&senha, CHAVE_LOGIN).ok().as_deref() == Some(&cfg.senha);
    let mut indisponivel = cfg.indisponivel_vezes;
    while let Some(l) = p.linha() {
        match C::ler(&l, FaseDoCliente::Normal).unwrap() {
            C::PedirFila if !aceita => {
                p.manda(&S::ContaRecusada { motivo: 'f', detalhe: String::new() });
                return;
            }
            C::PedirFila => {
                p.manda(&S::Fila(vec!["0".into(), "0".into(), "0".into(), "1".into(), "-1".into()]));
                p.manda(&S::Apelido("apelido".into()));
                p.manda(&S::Comunidade(0));
                p.manda(&S::EstadosDosServidores(vec![EstadoDeServidor {
                    id: IdServidor(601),
                    estado: 1,
                    completude: 110,
                    pode_entrar: true,
                }]));
                p.manda(&S::ContaAceita { moderador: false });
                p.manda(&S::PerguntaSecreta("pergunta".into()));
            }
            C::PedirServidores => p.manda(&S::ServidoresDaConta {
                assinatura_ms: 0,
                servidores: vec![(IdServidor(601), cfg.existentes.len() as u32)],
            }),
            C::EscolherServidor(IdServidor(601)) if indisponivel > 0 => {
                indisponivel -= 1;
                p.manda(&S::ServidorRecusado("d".into()));
            }
            C::EscolherServidor(IdServidor(601)) => p.manda(&S::EnderecoDoJogo {
                host: "127.0.0.1".into(),
                porta: porta_jogo,
                bilhete: Bilhete(BILHETE.into()),
            }),
            C::EscolherServidor(_) => p.manda(&S::ServidorRecusado("r".into())),
            _ => {}
        }
    }
}

fn resumo(id: i64, nome: &str) -> ResumoDePersonagem {
    ResumoDePersonagem {
        id: IdPersonagem(id),
        nome: nome.into(),
        nivel: 1,
        figura: IdFigura(80),
        cores: [Cor::NENHUMA; 3],
        equipamento: ",,,,".into(),
        vendedor: false,
        servidor: IdServidor(601),
        resto: vec!["0".into()],
    }
}

fn lado_jogo(mut p: Ponta, cfg: &Config) {
    p.manda(&S::BoasVindasDoJogo);
    let mut personagens: Vec<ResumoDePersonagem> =
        cfg.existentes.iter().enumerate().map(|(i, n)| resumo(100 + i as i64, n)).collect();
    let lista =
        |ps: &Vec<ResumoDePersonagem>| S::ListaDePersonagens { assinatura_ms: 86400000, personagens: ps.clone() };
    while let Some(l) = p.linha() {
        match C::ler(&l, FaseDoCliente::Normal).unwrap() {
            C::EntregarBilhete(b) if b.0 == BILHETE => p.manda(&S::BilheteAceito("0".into())),
            C::EntregarBilhete(_) => p.manda(&S::BilheteRecusado),
            C::PedirVersaoRegional => p.manda(&S::VersaoRegional("0".into())),
            C::PedirPersonagens => p.manda(&lista(&personagens)),
            C::CriarPersonagem { .. } if cfg.recusar_criacao => p.manda(&S::CriacaoRecusada(RecusaDeCriacao::Falhou)),
            C::CriarPersonagem { nome, .. } => {
                personagens.push(resumo(200, &nome));
                p.manda(&S::CriacaoAceita);
                p.manda(&S::Informacao("189".into())); // ruído no meio, como o servidor real faz
                p.manda(&lista(&personagens));
            }
            C::EscolherPersonagem(id) => match personagens.iter().find(|x| x.id == id) {
                Some(x) => p.manda(&S::PersonagemEscolhido(PersonagemEscolhido {
                    id,
                    nome: x.nome.clone(),
                    nivel: 1,
                    classe: 8,
                    sexo: 0,
                    figura: IdFigura(80),
                    cores: [Cor::NENHUMA; 3],
                    inventario: String::new(),
                })),
                None => p.manda(&S::EscolhaRecusada),
            },
            C::CriarJogo(1) => {
                p.manda(&S::JogoCriado { estado: 1, nome: "x".into() });
                p.manda(&S::Desconhecida("As1000|0|100".into()));
                let (id, data, chave) = cfg.mapa.clone();
                p.manda(&S::DadosDoMapa { mapa: IdMapa(id), data: DataDoMapa(data), chave: ChaveDeMapa(chave) });
            }
            C::PedirConteudoDoMapa => {
                p.manda(&S::AtoresDoMapa(vec!["+300;1;0;200;Ator;8;80^100;0".into()]));
                p.manda(&S::MapaCompleto);
            }
            _ => {}
        }
    }
}
