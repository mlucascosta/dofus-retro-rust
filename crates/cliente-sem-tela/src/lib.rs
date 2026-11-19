//! Cliente sem tela: faz pela rede o que o cliente do jogo faz até ficar parado no primeiro mapa.
//!
//! Passos: login (versão, conta, senha cifrada, fila), lista de servidores, escolha do servidor (com novas tentativas
//! enquanto o jogo ainda não se anunciou ao login), entrada no jogo com o bilhete, lista de personagens, criação se
//! o personagem não existe, escolha, criação do jogo, mapa e conteúdo do mapa. Com a pasta do cliente, abre o
//! arquivo do mapa e decifra as células com a chave recebida.

use retro_dados::mapa::ArquivoDeMapa;
use retro_protocolo::ids::{Cor, IdClasse, IdServidor, Sexo};
use retro_protocolo::quadro::{quadro_do_cliente, LeitorDeQuadros, Sentido};
use retro_protocolo::{cifra, MensagemDoCliente as C, MensagemDoServidor as S};
use std::fmt;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Opcoes {
    /// Endereço do login, `host:porta`.
    pub login: String,
    pub conta: String,
    pub senha: String,
    pub nome: String,
    pub classe: IdClasse,
    pub sexo: Sexo,
    pub servidor: IdServidor,
    pub versao: String,
    /// Pasta do cliente (com `data/maps`), para conferir e decifrar o arquivo do mapa.
    pub pasta_do_cliente: Option<PathBuf>,
    /// Quantas vezes pedir o servidor enquanto ele responde "indisponível".
    pub tentativas_de_servidor: u32,
    pub espera_entre_tentativas: Duration,
    /// Espera antes de abrir o jogo (o login avisa o jogo por outro canal).
    pub espera_antes_do_jogo: Duration,
    pub tempo_limite: Duration,
    /// Se o host do jogo devolvido pelo login deve ser trocado pelo host do login (útil atrás de redirecionamento).
    pub usar_host_do_login: bool,
}

impl Default for Opcoes {
    fn default() -> Self {
        Opcoes {
            login: "127.0.0.1:450".into(),
            conta: "tester".into(),
            senha: "tester".into(),
            nome: "Provador".into(),
            classe: IdClasse(8),
            sexo: Sexo::Masculino,
            servidor: IdServidor(601),
            versao: retro_protocolo::VERSAO_DO_CLIENTE.into(),
            pasta_do_cliente: None,
            tentativas_de_servidor: 15,
            espera_entre_tentativas: Duration::from_secs(2),
            espera_antes_do_jogo: Duration::from_secs(2),
            tempo_limite: Duration::from_secs(30),
            usar_host_do_login: false,
        }
    }
}

#[derive(Debug)]
pub enum ErroDoCliente {
    Rede(std::io::Error),
    Protocolo(retro_protocolo::ErroDeProtocolo),
    /// O servidor fechou a conexão esperando algo.
    Fechou {
        esperava: &'static str,
        recentes: Vec<String>,
    },
    TempoEsgotado {
        esperava: &'static str,
        recentes: Vec<String>,
    },
    /// O servidor recusou um passo (o texto diz qual e por quê).
    Recusado(String),
    /// Falha ao abrir ou decifrar o arquivo do mapa.
    Mapa(String),
}

impl fmt::Display for ErroDoCliente {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErroDoCliente::Rede(e) => write!(f, "erro de rede: {e}"),
            ErroDoCliente::Protocolo(e) => write!(f, "erro de protocolo: {e}"),
            ErroDoCliente::Fechou { esperava, recentes } => {
                write!(f, "o servidor fechou a conexão; esperava {esperava}; recebi {recentes:?}")
            }
            ErroDoCliente::TempoEsgotado { esperava, recentes } => {
                write!(f, "tempo esgotado esperando {esperava}; recebi {recentes:?}")
            }
            ErroDoCliente::Recusado(m) => f.write_str(m),
            ErroDoCliente::Mapa(m) => write!(f, "arquivo do mapa: {m}"),
        }
    }
}

impl std::error::Error for ErroDoCliente {}

impl From<std::io::Error> for ErroDoCliente {
    fn from(e: std::io::Error) -> Self {
        ErroDoCliente::Rede(e)
    }
}

impl From<retro_protocolo::ErroDeProtocolo> for ErroDoCliente {
    fn from(e: retro_protocolo::ErroDeProtocolo) -> Self {
        ErroDoCliente::Protocolo(e)
    }
}

/// Uma conexão com o login ou com o jogo, lendo mensagens tipadas.
pub struct Conexao {
    fio: TcpStream,
    leitor: LeitorDeQuadros,
    /// Últimas mensagens recebidas que não eram as esperadas (para diagnóstico).
    pub recentes: Vec<String>,
}

impl Conexao {
    pub fn conectar(endereco: SocketAddr, tempo: Duration) -> Result<Self, ErroDoCliente> {
        let fio = TcpStream::connect_timeout(&endereco, tempo)?;
        fio.set_nodelay(true)?;
        Ok(Conexao { fio, leitor: LeitorDeQuadros::new(Sentido::DoServidor), recentes: Vec::new() })
    }

    /// Manda as mensagens num pacote só (uma linha cada).
    pub fn enviar(&mut self, mensagens: &[C]) -> Result<(), ErroDoCliente> {
        let linhas: Vec<String> = mensagens.iter().map(C::escrever).collect();
        self.fio.write_all(&quadro_do_cliente(&linhas))?;
        Ok(())
    }

    /// Espera a primeira mensagem para a qual `aceita` devolve verdadeiro; as outras ficam em `recentes`.
    pub fn esperar(
        &mut self,
        esperava: &'static str,
        tempo: Duration,
        aceita: impl Fn(&S) -> bool,
    ) -> Result<S, ErroDoCliente> {
        let fim = Instant::now() + tempo;
        let mut buf = [0u8; 65536];
        loop {
            while let Some(t) = self.leitor.proxima() {
                let m = S::ler_ou_cru(&t);
                if aceita(&m) {
                    return Ok(m);
                }
                self.recentes.push(t.chars().take(60).collect());
                if self.recentes.len() > 12 {
                    self.recentes.remove(0);
                }
            }
            let agora = Instant::now();
            if agora >= fim {
                return Err(ErroDoCliente::TempoEsgotado { esperava, recentes: self.recentes.clone() });
            }
            self.fio.set_read_timeout(Some((fim - agora).max(Duration::from_millis(50))))?;
            match self.fio.read(&mut buf) {
                Ok(0) => return Err(ErroDoCliente::Fechou { esperava, recentes: self.recentes.clone() }),
                Ok(n) => self.leitor.alimentar(&buf[..n])?,
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

fn resolver(endereco: &str) -> Result<SocketAddr, ErroDoCliente> {
    endereco.to_socket_addrs()?.next().ok_or_else(|| {
        ErroDoCliente::Rede(std::io::Error::new(std::io::ErrorKind::NotFound, format!("endereço sem IP: {endereco}")))
    })
}

/// O que a prova levantou, além dos passos impressos.
#[derive(Debug, Clone, Default)]
pub struct Relatorio {
    pub passos: Vec<String>,
    pub personagem: Option<i64>,
    pub mapa: Option<u32>,
    pub celulas: Option<usize>,
}

/// Executa a prova inteira, escrevendo cada passo em `saida`.
pub fn provar(o: &Opcoes, saida: &mut dyn Write) -> Result<Relatorio, ErroDoCliente> {
    let mut r = Relatorio::default();
    let mut ok = |r: &mut Relatorio, texto: String| {
        let _ = writeln!(saida, "  ok  {texto}");
        let _ = saida.flush();
        r.passos.push(texto);
    };
    let tempo = o.tempo_limite;

    // ----- login -----
    let end_login = resolver(&o.login)?;
    let mut login = Conexao::conectar(end_login, tempo)?;
    let chave = match login.esperar("HC", tempo, |m| matches!(m, S::ChaveDeLogin(_)))? {
        S::ChaveDeLogin(k) => k,
        _ => unreachable!(),
    };
    login.enviar(&[C::Versao(o.versao.clone())])?;
    login.enviar(&[C::Conta(o.conta.clone()), C::Senha(cifra::cifrar_senha(&o.senha, &chave)?)])?;
    login.enviar(&[C::PedirFila])?;
    match login.esperar("AlK/AlE", tempo, |m| matches!(m, S::ContaAceita { .. } | S::ContaRecusada { .. }))? {
        S::ContaRecusada { motivo, detalhe } => {
            return Err(ErroDoCliente::Recusado(format!("o login recusou a conta (AlE{motivo}{detalhe})")))
        }
        _ => ok(&mut r, format!("login aceitou a conta \"{}\" com senha cifrada", o.conta)),
    }
    login.enviar(&[C::PedirServidores])?;
    login.esperar("AxK", tempo, |m| matches!(m, S::ServidoresDaConta { .. }))?;
    let mut resposta = None;
    for tentativa in 0..o.tentativas_de_servidor.max(1) {
        login.enviar(&[C::EscolherServidor(o.servidor)])?;
        let m = login.esperar("AYK/AXE", tempo, |m| matches!(m, S::EnderecoDoJogo { .. } | S::ServidorRecusado(_)))?;
        if matches!(&m, S::ServidorRecusado(x) if x == "d") && tentativa + 1 < o.tentativas_de_servidor {
            std::thread::sleep(o.espera_entre_tentativas);
            continue;
        }
        resposta = Some(m);
        break;
    }
    let (host, porta, bilhete) = match resposta {
        Some(S::EnderecoDoJogo { host, porta, bilhete }) => (host, porta, bilhete),
        Some(S::ServidorRecusado(x)) => {
            return Err(ErroDoCliente::Recusado(format!("o login não liberou o servidor {} (AXE{x})", o.servidor)))
        }
        _ => return Err(ErroDoCliente::Recusado("o login não respondeu à escolha de servidor".into())),
    };
    let host = if o.usar_host_do_login { end_login.ip().to_string() } else { host };
    ok(&mut r, format!("login entregou o servidor de jogo em {host}:{porta}"));

    // ----- jogo -----
    std::thread::sleep(o.espera_antes_do_jogo);
    let mut jogo = Conexao::conectar(resolver(&format!("{host}:{porta}"))?, tempo)?;
    jogo.esperar("HG", tempo, |m| matches!(m, S::BoasVindasDoJogo))?;
    jogo.enviar(&[C::EntregarBilhete(bilhete)])?;
    if let S::BilheteRecusado =
        jogo.esperar("ATK/ATE", tempo, |m| matches!(m, S::BilheteAceito(_) | S::BilheteRecusado))?
    {
        return Err(ErroDoCliente::Recusado("o jogo recusou o bilhete (ATE)".into()));
    }
    jogo.enviar(&[C::PedirVersaoRegional])?;
    jogo.esperar("AV", tempo, |m| matches!(m, S::VersaoRegional(_)))?;
    jogo.enviar(&[C::PedirPersonagens])?;
    let lista = |m: &S| matches!(m, S::ListaDePersonagens { .. });
    let mut personagens = match jogo.esperar("ALK", tempo, lista)? {
        S::ListaDePersonagens { personagens, .. } => personagens,
        _ => unreachable!(),
    };
    ok(&mut r, format!("jogo aceitou a entrada e listou {} personagem(ns)", personagens.len()));
    if !personagens.iter().any(|p| p.nome == o.nome) {
        jogo.enviar(&[C::CriarPersonagem {
            nome: o.nome.clone(),
            classe: o.classe,
            sexo: o.sexo,
            cores: [Cor::NENHUMA; 3],
        }])?;
        if let S::CriacaoRecusada(motivo) =
            jogo.esperar("AAK/AAE", tempo, |m| matches!(m, S::CriacaoAceita | S::CriacaoRecusada(_)))?
        {
            return Err(ErroDoCliente::Recusado(format!(
                "o jogo não criou o personagem da classe {} ({motivo:?})",
                o.classe
            )));
        }
        personagens = match jogo.esperar("ALK", tempo, lista)? {
            S::ListaDePersonagens { personagens, .. } => personagens,
            _ => unreachable!(),
        };
        ok(&mut r, format!("personagem \"{}\" criado na classe {}", o.nome, o.classe));
    } else {
        ok(&mut r, format!("personagem \"{}\" já existia", o.nome));
    }
    let p = personagens
        .iter()
        .find(|p| p.nome == o.nome)
        .ok_or_else(|| ErroDoCliente::Recusado(format!("\"{}\" não apareceu na lista depois de criado", o.nome)))?;
    ok(&mut r, format!("\"{}\" está no nível {} com a figura {}", p.nome, p.nivel, p.figura));
    r.personagem = Some(p.id.0);
    jogo.enviar(&[C::EscolherPersonagem(p.id)])?;
    let longo = tempo * 2;
    if let S::EscolhaRecusada =
        jogo.esperar("ASK/ASE", longo, |m| matches!(m, S::PersonagemEscolhido(_) | S::EscolhaRecusada))?
    {
        return Err(ErroDoCliente::Recusado("o jogo não deixou escolher o personagem (ASE)".into()));
    }
    jogo.enviar(&[C::CriarJogo(1)])?;
    let (mapa, data, chave) = match jogo.esperar("GDM", longo, |m| matches!(m, S::DadosDoMapa { .. }))? {
        S::DadosDoMapa { mapa, data, chave } => (mapa, data, chave),
        _ => unreachable!(),
    };
    ok(&mut r, format!("\"{}\" entrou no mapa {}", p.nome, mapa));
    r.mapa = Some(mapa.0);
    jogo.enviar(&[C::PedirConteudoDoMapa])?;
    jogo.esperar("GDK", longo, |m| matches!(m, S::MapaCompleto))?;
    ok(&mut r, "o jogo mandou o conteúdo do mapa".into());

    if let Some(pasta) = &o.pasta_do_cliente {
        let prefixo = format!("{}_{}", mapa.0, data.0);
        let dir = pasta.join("data").join("maps");
        let achado = std::fs::read_dir(&dir)
            .map_err(|e| ErroDoCliente::Mapa(format!("{}: {e}", dir.display())))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| {
                p.file_name().is_some_and(|n| {
                    let n = n.to_string_lossy();
                    n.starts_with(&prefixo) && n.ends_with(".swf")
                })
            })
            .ok_or_else(|| ErroDoCliente::Mapa(format!("o cliente não tem o arquivo do mapa {prefixo}")))?;
        let arq = ArquivoDeMapa::abrir(&achado).map_err(|e| ErroDoCliente::Mapa(e.to_string()))?;
        let cels = arq
            .celulas(&chave.0)
            .map_err(|e| ErroDoCliente::Mapa(format!("não decifrou com a chave recebida: {e}")))?;
        let andaveis = cels.iter().filter(|c| c.andavel()).count();
        ok(
            &mut r,
            format!(
                "o arquivo do mapa ({}) decifrou com a chave recebida: {}x{}, {} células, {} andáveis",
                achado.file_name().unwrap_or_default().to_string_lossy(),
                arq.largura,
                arq.altura,
                cels.len(),
                andaveis
            ),
        );
        r.celulas = Some(cels.len());
    }
    Ok(r)
}
