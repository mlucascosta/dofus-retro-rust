//! PNG mínimo: lê imagens de 8 bits por canal (cinza, cinza+alfa, RGB, RGBA e paleta), sem entrelaçamento, que é o
//! que o conversor grava; e escreve RGBA (usado pelos testes para montar folhas sintéticas).
//!
//! O resultado é sempre RGBA de 8 bits, linha por linha, de cima para baixo.

use crate::erro::ErroDeDados;
use std::io::{Read, Write};

const ASSINATURA: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Imagem RGBA na memória.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imagem {
    pub largura: u32,
    pub altura: u32,
    /// 4 bytes por ponto (vermelho, verde, azul, alfa).
    pub rgba: Vec<u8>,
}

impl Imagem {
    pub fn nova(largura: u32, altura: u32) -> Self {
        Imagem { largura, altura, rgba: vec![0; largura as usize * altura as usize * 4] }
    }

    pub fn ponto(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.largura || y >= self.altura {
            return None;
        }
        let i = (y as usize * self.largura as usize + x as usize) * 4;
        Some([self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]])
    }

    pub fn pintar(&mut self, x: u32, y: u32, cor: [u8; 4]) {
        if x < self.largura && y < self.altura {
            let i = (y as usize * self.largura as usize + x as usize) * 4;
            self.rgba[i..i + 4].copy_from_slice(&cor);
        }
    }

    /// Recorte (para tirar um quadro de uma página de folha).
    pub fn recorte(&self, x: u32, y: u32, largura: u32, altura: u32) -> Option<Imagem> {
        if x.checked_add(largura)? > self.largura || y.checked_add(altura)? > self.altura {
            return None;
        }
        let mut out = Imagem::nova(largura, altura);
        for linha in 0..altura as usize {
            let de = ((y as usize + linha) * self.largura as usize + x as usize) * 4;
            let para = linha * largura as usize * 4;
            out.rgba[para..para + largura as usize * 4].copy_from_slice(&self.rgba[de..de + largura as usize * 4]);
        }
        Some(out)
    }

    /// Caixa dos pontos com alfa diferente de zero: (x0, y0, x1, y1), fim exclusivo. Nenhuma se tudo transparente.
    pub fn caixa_visivel(&self) -> Option<(u32, u32, u32, u32)> {
        let mut c: Option<(u32, u32, u32, u32)> = None;
        for y in 0..self.altura {
            for x in 0..self.largura {
                if self.rgba[(y as usize * self.largura as usize + x as usize) * 4 + 3] != 0 {
                    c = Some(match c {
                        None => (x, y, x + 1, y + 1),
                        Some((a, b, cc, d)) => (a.min(x), b.min(y), cc.max(x + 1), d.max(y + 1)),
                    });
                }
            }
        }
        c
    }
}

fn erro(m: &str) -> ErroDeDados {
    ErroDeDados::Formato(format!("PNG: {m}"))
}

/// Largura e altura, lidas do cabeçalho (sem decodificar).
pub fn tamanho(bytes: &[u8]) -> Result<(u32, u32), ErroDeDados> {
    if bytes.len() < 24 || &bytes[..8] != ASSINATURA || &bytes[12..16] != b"IHDR" {
        return Err(erro("assinatura ou cabeçalho ausente"));
    }
    let n = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Ok((n(16), n(20)))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i16::from(a), i16::from(b), i16::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Decodifica um PNG.
pub fn ler(bytes: &[u8]) -> Result<Imagem, ErroDeDados> {
    let (largura, altura) = tamanho(bytes)?;
    if largura == 0 || altura == 0 || u64::from(largura) * u64::from(altura) > 1 << 28 {
        return Err(erro("tamanho fora do limite"));
    }
    let (profundidade, tipo, entrelacado) = (bytes[24], bytes[25], bytes[28]);
    if profundidade != 8 {
        return Err(erro("só 8 bits por canal"));
    }
    if entrelacado != 0 {
        return Err(erro("entrelaçamento não suportado"));
    }
    let canais = match tipo {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return Err(erro("tipo de cor desconhecido")),
    };
    let mut p = 8;
    let mut dados = Vec::new();
    let mut paleta: Vec<[u8; 4]> = Vec::new();
    while p + 8 <= bytes.len() {
        let n = u32::from_be_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]) as usize;
        let nome = &bytes[p + 4..p + 8];
        let corpo = bytes.get(p + 8..p + 8 + n).ok_or_else(|| erro("bloco truncado"))?;
        match nome {
            b"PLTE" => paleta = corpo.chunks_exact(3).map(|c| [c[0], c[1], c[2], 255]).collect(),
            b"tRNS" if tipo == 3 => {
                for (i, a) in corpo.iter().enumerate() {
                    if let Some(c) = paleta.get_mut(i) {
                        c[3] = *a;
                    }
                }
            }
            b"IDAT" => dados.extend_from_slice(corpo),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + n;
    }
    let mut cru = Vec::new();
    flate2::read::ZlibDecoder::new(&dados[..]).read_to_end(&mut cru).map_err(|e| erro(&e.to_string()))?;
    let passo = largura as usize * canais;
    if cru.len() < (passo + 1) * altura as usize {
        return Err(erro("dados da imagem incompletos"));
    }
    let mut linhas = vec![0u8; passo * altura as usize];
    for y in 0..altura as usize {
        let filtro = cru[y * (passo + 1)];
        let entrada = &cru[y * (passo + 1) + 1..(y + 1) * (passo + 1)];
        let (antes, resto) = linhas.split_at_mut(y * passo);
        let cima: &[u8] = if y == 0 { &[] } else { &antes[(y - 1) * passo..] };
        let linha = &mut resto[..passo];
        for i in 0..passo {
            let a = if i >= canais { linha[i - canais] } else { 0 };
            let b = cima.get(i).copied().unwrap_or(0);
            let c = if i >= canais { cima.get(i - canais).copied().unwrap_or(0) } else { 0 };
            let x = entrada[i];
            linha[i] = match filtro {
                0 => x,
                1 => x.wrapping_add(a),
                2 => x.wrapping_add(b),
                3 => x.wrapping_add(((u16::from(a) + u16::from(b)) / 2) as u8),
                4 => x.wrapping_add(paeth(a, b, c)),
                _ => return Err(erro("filtro de linha desconhecido")),
            };
        }
    }
    let mut img = Imagem::nova(largura, altura);
    for (i, px) in img.rgba.chunks_exact_mut(4).enumerate() {
        let s = &linhas[i * canais..i * canais + canais];
        px.copy_from_slice(&match tipo {
            0 => [s[0], s[0], s[0], 255],
            2 => [s[0], s[1], s[2], 255],
            3 => *paleta.get(usize::from(s[0])).ok_or_else(|| erro("índice fora da paleta"))?,
            4 => [s[0], s[0], s[0], s[1]],
            _ => [s[0], s[1], s[2], s[3]],
        });
    }
    Ok(img)
}

fn crc(dados: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in dados {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn bloco(out: &mut Vec<u8>, nome: &[u8; 4], corpo: &[u8]) {
    out.extend_from_slice(&(corpo.len() as u32).to_be_bytes());
    let ini = out.len();
    out.extend_from_slice(nome);
    out.extend_from_slice(corpo);
    let c = crc(&out[ini..]);
    out.extend_from_slice(&c.to_be_bytes());
}

/// Codifica RGBA de 8 bits (sem filtro de linha; comprimido).
pub fn escrever(img: &Imagem) -> Vec<u8> {
    let mut out = ASSINATURA.to_vec();
    let mut cab = Vec::with_capacity(13);
    cab.extend_from_slice(&img.largura.to_be_bytes());
    cab.extend_from_slice(&img.altura.to_be_bytes());
    cab.extend_from_slice(&[8, 6, 0, 0, 0]);
    bloco(&mut out, b"IHDR", &cab);
    let passo = img.largura as usize * 4;
    let mut cru = Vec::with_capacity((passo + 1) * img.altura as usize);
    for linha in img.rgba.chunks_exact(passo.max(1)) {
        cru.push(0);
        cru.extend_from_slice(linha);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&cru).expect("compressão em memória não falha");
    bloco(&mut out, b"IDAT", &z.finish().expect("compressão em memória não falha"));
    bloco(&mut out, b"IEND", &[]);
    out
}
