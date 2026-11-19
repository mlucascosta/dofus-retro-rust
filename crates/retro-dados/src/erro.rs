use std::fmt;

#[derive(Debug)]
pub enum ErroDeDados {
    Io(std::io::Error),
    /// Não começa com FWS nem CWS.
    NaoESwf,
    /// Arquivo comprimido com LZMA (ZWS): não usado pelo cliente 1.39.8.
    CompressaoNaoSuportada,
    Descompressao(String),
    /// Acabaram os bytes no meio de uma estrutura.
    Truncado(&'static str),
    /// Instrução de código que o leitor de dados não executa.
    InstrucaoNaoSuportada(u8),
    PilhaVazia,
    ConstanteInexistente(u16),
    /// Campo que o arquivo deveria ter e não tem.
    CampoAusente(&'static str),
    /// Texto que deveria ser hexadecimal e não é.
    NaoEHexadecimal(usize),
    ChaveVazia,
    /// O texto decifrado tem caractere fora do alfabeto das células (chave errada).
    ForaDoAlfabeto {
        posicao: usize,
    },
    /// O texto das células não tem tamanho múltiplo de 10.
    TamanhoDeCelulas(usize),
    /// Arquivo de formato de destino fora do esperado.
    Formato(String),
}

impl fmt::Display for ErroDeDados {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ErroDeDados as E;
        match self {
            E::Io(e) => write!(f, "erro de leitura: {e}"),
            E::NaoESwf => write!(f, "não é arquivo Flash (sem FWS/CWS no começo)"),
            E::CompressaoNaoSuportada => write!(f, "arquivo Flash comprimido com LZMA não é suportado"),
            E::Descompressao(e) => write!(f, "falha ao descomprimir: {e}"),
            E::Truncado(onde) => write!(f, "arquivo truncado em {onde}"),
            E::InstrucaoNaoSuportada(op) => write!(f, "instrução 0x{op:02x} não é suportada pelo leitor de dados"),
            E::PilhaVazia => write!(f, "código tirou da pilha vazia"),
            E::ConstanteInexistente(i) => write!(f, "constante {i} fora da tabela"),
            E::CampoAusente(c) => write!(f, "campo ausente: {c}"),
            E::NaoEHexadecimal(p) => write!(f, "texto não hexadecimal na posição {p}"),
            E::ChaveVazia => write!(f, "chave de mapa vazia"),
            E::ForaDoAlfabeto { posicao } => {
                write!(f, "caractere fora do alfabeto das células na posição {posicao} (chave errada?)")
            }
            E::TamanhoDeCelulas(n) => write!(f, "{n} caracteres não formam células de 10"),
            E::Formato(m) => write!(f, "formato de destino: {m}"),
        }
    }
}

impl std::error::Error for ErroDeDados {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ErroDeDados::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for ErroDeDados {
    fn from(e: std::io::Error) -> Self {
        ErroDeDados::Io(e)
    }
}
