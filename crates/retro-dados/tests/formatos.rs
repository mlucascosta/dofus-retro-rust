//! Formatos de destino das famílias de arte e som: tudo montado aqui com dados inventados (quadrados, silêncio).

use retro_dados::avm1::Maquina;
use retro_dados::destino::MapaClaro;
use retro_dados::efeito::{Comportamento, Efeito, Entrada};
use retro_dados::folha::{Camada, Evento, FolhaDeQuadros};
use retro_dados::grafico_de_mapa::{canto_na_tela, pecas_do_mapa, CamadaDoMapa, GraficosDeMapa, ESCALA_DO_GIRO};
use retro_dados::leiaute::Leiaute;
use retro_dados::mapa::{CamadasDaCelula, CamposDaCelula, Celula};
use retro_dados::pacote::{Estado, Pacote, FAMILIAS};
use retro_dados::png::{self, Imagem};
use retro_dados::som::{self, IndiceDeSons, TipoDeSom};
use retro_dados::swf::escrita::Codigo;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("retro-formatos-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Página com quadrados coloridos: um quadrado de 4×4 por quadro, em (x, y).
fn pagina(largura: u32, altura: u32, quadrados: &[(u32, u32, [u8; 4])]) -> Imagem {
    let mut img = Imagem::nova(largura, altura);
    for &(x, y, cor) in quadrados {
        for dy in 0..4 {
            for dx in 0..4 {
                img.pintar(x + dx, y + dy, cor);
            }
        }
    }
    img
}

#[test]
fn png_ida_e_volta_e_recorte() {
    let img = pagina(10, 6, &[(1, 1, [200, 10, 20, 255]), (6, 2, [0, 0, 255, 128])]);
    let bytes = png::escrever(&img);
    assert_eq!(png::tamanho(&bytes).unwrap(), (10, 6));
    let lida = png::ler(&bytes).unwrap();
    assert_eq!(lida, img);
    assert_eq!(lida.ponto(2, 2), Some([200, 10, 20, 255]));
    assert_eq!(lida.caixa_visivel(), Some((1, 1, 10, 6)));
    let r = lida.recorte(6, 2, 4, 4).unwrap();
    assert_eq!(r.ponto(0, 0), Some([0, 0, 255, 128]));
    assert!(lida.recorte(8, 0, 4, 4).is_none());
    assert!(png::ler(b"nada disso").is_err());
}

#[test]
fn png_com_filtros_de_linha_e_paleta() {
    // PNG de paleta 2×2 com filtro "sub" na 2ª linha, montado à mão.
    use std::io::Write;
    let crc = |d: &[u8]| {
        let mut c = 0xFFFF_FFFFu32;
        for &b in d {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    };
    let bloco = |out: &mut Vec<u8>, nome: &[u8], corpo: &[u8]| {
        out.extend_from_slice(&(corpo.len() as u32).to_be_bytes());
        let mut c = nome.to_vec();
        c.extend_from_slice(corpo);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc(&c).to_be_bytes());
    };
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    bloco(&mut b, b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 3, 0, 0, 0]);
    bloco(&mut b, b"PLTE", &[255, 0, 0, 0, 255, 0]);
    bloco(&mut b, b"tRNS", &[255, 64]);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&[0, 0, 1, 1, 1, 0]).unwrap(); // linha 1: [0, 1]; linha 2 (sub): [1, 1+0=1]
    bloco(&mut b, b"IDAT", &z.finish().unwrap());
    bloco(&mut b, b"IEND", &[]);
    let img = png::ler(&b).unwrap();
    assert_eq!(img.ponto(0, 0), Some([255, 0, 0, 255]));
    assert_eq!(img.ponto(1, 0), Some([0, 255, 0, 64]));
    assert_eq!(img.ponto(0, 1), Some([0, 255, 0, 64]));
    assert_eq!(img.ponto(1, 1), Some([0, 255, 0, 64]));
}

fn folha_json(extra_anim: &str) -> String {
    format!(
        r#"{{"formato":"folha-2","origem":"teste.swf","zoom":2,"quadros_por_segundo":24,
        "casas_de_cor":{{"2":1}},"chaves_da_mascara":{{"1":[255,0,0],"2":[0,255,0]}},
        "paginas":[{{"base":"base_0.png","mascara":"mascara_0.png","largura":16,"altura":8}}],
        "animacoes":[
          {{"nome":"walkR_Front","acao":"walk","direcao":"R","camada":"frente","largura":4,"altura":4,
            "ancora":[2,4],"ancora_conferida":true,"quadros":[[0,0,0],[0,4,0],[0,8,0]],
            "eventos":[{{"quadro":1,"tipo":"som","nome":"passo","som":"efeito_sonoro/7"}},{{"quadro":2,"tipo":"fim"}}],
            "encaixes":{{"2:R":[[1.5,2,1,0,0,1],null,[2.5,2,1,0,0,1]]}}}},
          {{"nome":"12","acao":"12","direcao":"","largura":4,"altura":4,"ancora":[2,3],"ancora_conferida":true,
            "quadros":[[0,12,4]],"aleatorio":true,"numero":12{extra_anim}}}
        ]}}"#
    )
}

fn gravar_folha(dir: &std::path::Path, json: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let base = pagina(
        16,
        8,
        &[(0, 0, [90, 90, 90, 255]), (4, 0, [90, 90, 90, 255]), (8, 0, [90, 90, 90, 255]), (12, 4, [1, 2, 3, 255])],
    );
    let masc = pagina(16, 8, &[(4, 0, [0, 255, 0, 255])]);
    std::fs::write(dir.join("base_0.png"), png::escrever(&base)).unwrap();
    std::fs::write(dir.join("mascara_0.png"), png::escrever(&masc)).unwrap();
    std::fs::write(dir.join("folha.json"), json).unwrap();
}

#[test]
fn folha_2_le_quadros_eventos_encaixes_e_casas() {
    let dir = pasta("folha");
    gravar_folha(&dir, &folha_json(""));
    let f = FolhaDeQuadros::abrir(&dir).unwrap();
    assert_eq!((f.zoom, f.paginas.len(), f.animacoes.len()), (2, 1, 2));
    let a = f.animacao("walkR_Front").unwrap();
    assert_eq!((a.acao.as_str(), a.direcao.as_str(), a.camada), ("walk", "R", Some(Camada::Frente)));
    assert_eq!(a.quadros.len(), 3);
    assert_eq!(a.eventos[1].evento, Evento::Fim);
    let sons: Vec<_> = FolhaDeQuadros::sons(a).collect();
    assert_eq!(sons, vec![(1, "passo", Some("efeito_sonoro/7"))]);
    let enc = &a.encaixes["2:R"];
    assert!(enc[1].is_none() && enc[2].unwrap().x == 2.5);
    let (base, mascara) = f.pagina(0).unwrap();
    let q1 = f.quadro(&base, a, 1).unwrap();
    assert_eq!(q1.ponto(0, 0), Some([90, 90, 90, 255]));
    let m1 = f.quadro(mascara.as_ref().unwrap(), a, 1).unwrap();
    assert_eq!(f.casa_do_ponto(m1.ponto(1, 1).unwrap()), Some(2));
    assert_eq!(f.casa_do_ponto(f.quadro(mascara.as_ref().unwrap(), a, 0).unwrap().ponto(1, 1).unwrap()), None);
    let objeto = f.animacao("12").unwrap();
    assert!(objeto.aleatorio && objeto.numero == Some(12));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn folha_2_recusa_o_que_nao_bate() {
    let dir = pasta("folha-ruim");
    // quadro fora da página
    let ruim = folha_json("").replace("[0,12,4]", "[0,14,6]");
    assert!(FolhaDeQuadros::ler_metadados(&dir, &ruim).is_err());
    // evento depois do último quadro
    let ruim = folha_json("").replace(r#""quadro":2,"tipo":"fim""#, r#""quadro":3,"tipo":"fim""#);
    assert!(FolhaDeQuadros::ler_metadados(&dir, &ruim).is_err());
    // encaixe com número de quadros diferente
    let ruim = folha_json("").replace(",null,", ",");
    assert!(FolhaDeQuadros::ler_metadados(&dir, &ruim).is_err());
    // página com nome que sai da pasta
    let ruim = folha_json("").replace("\"base_0.png\"", "\"../x.png\"");
    assert!(FolhaDeQuadros::ler_metadados(&dir, &ruim).is_err());
    // página com tamanho diferente do declarado
    gravar_folha(&dir, &folha_json("").replace("\"largura\":16", "\"largura\":17"));
    assert!(FolhaDeQuadros::abrir(&dir).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Quadro MPEG-1 camada III, 128 kbit/s, 44,1 kHz, mono, sem dados (silêncio): 417 bytes.
fn quadro_mp3() -> Vec<u8> {
    let mut q = vec![0xFF, 0xFB, 0x90, 0xC4];
    q.resize(417, 0);
    q
}

#[test]
fn mp3_quadros_e_duracao() {
    let q = som::quadro_mp3(&quadro_mp3()).unwrap();
    assert_eq!((q.taxa, q.kbps, q.canais, q.amostras, q.tamanho), (44100, 128, 1, 1152, 417));
    let mut arquivo = b"ID3\x03\0\0\0\0\0\x02xx".to_vec();
    for _ in 0..40 {
        arquivo.extend(quadro_mp3());
    }
    let (n, ms) = som::duracao_mp3(&arquivo).unwrap();
    assert_eq!((n, ms), (40, 40 * 1152 * 1000 / 44100));
    assert!(som::duracao_mp3(&[0u8; 100]).is_err());
}

#[test]
fn indice_de_sons_e_trilha_do_mapa() {
    let t = r#"{"formato":"sons-1","sons":[
      {"id":"musica/32","tipo":"musica","numero":32,"nome":"tema.mp3","arquivo":"sons/musicas/tema.mp3","laco":true,"volume":80,"deslocamento":0,"duracao_ms":1000},
      {"id":"efeito_sonoro/7","tipo":"efeito_sonoro","numero":7,"nome":"fx.mp3","arquivo":"sons/efeitos/fx.mp3","laco":false,"volume":100},
      {"id":"efeito_sonoro/nome/Bicho_Grito","tipo":"efeito_sonoro","numero":null,"nome":"Bicho_Grito","arquivo":"sons/efeitos/Bicho_Grito.mp3"}],
      "nomes":{"luta_planicie":"musica/32","passo":"efeito_sonoro/7","bicho_grito":"efeito_sonoro/nome/Bicho_Grito"},
      "ambientes":[{"numero":3,"fundo":["efeito_sonoro/7"],"esporadicos":[],"intervalo_min_s":15,"intervalo_max_s":30}]}"#;
    let i = IndiceDeSons::ler(t).unwrap();
    assert_eq!(i.musica(32).unwrap().volume, 80);
    assert!(i.musica(32).unwrap().laco);
    assert_eq!(i.efeito(7).unwrap().tipo, TipoDeSom::Efeito);
    assert_eq!(i.por_nome("BICHO_GRITO").unwrap().numero, None);
    assert_eq!(i.por_nome("Passo").unwrap().id, "efeito_sonoro/7");
    assert_eq!(i.ambiente(3).unwrap().intervalo_s, (15.0, 30.0));
    assert!(IndiceDeSons::ler(&t.replace("sons/efeitos/fx.mp3", "../fx.mp3")).is_err());
    assert!(IndiceDeSons::ler(&t.replace("sons-1", "sons-9")).is_err());

    let mut campos = BTreeMap::new();
    campos.insert("musicId".to_owned(), "32".to_owned());
    campos.insert("ambianceId".to_owned(), "0".to_owned());
    let mapa = MapaClaro { id: 1, largura: 2, altura: 2, campos, celulas: vec![] };
    let trilha = som::trilha_do_mapa(&mapa);
    assert_eq!((trilha.musica, trilha.ambiente), (Some(32), None));
}

fn celula(c: CamposDaCelula, k: CamadasDaCelula) -> Celula {
    Celula::montar(&c).com_camadas(&k)
}

#[test]
fn bits_de_giro_e_espelho_da_celula() {
    let k = CamadasDaCelula {
        giro_do_chao: 3,
        chao_espelhado: true,
        giro_do_objeto1: 2,
        objeto1_espelhado: true,
        objeto2_espelhado: true,
    };
    let c = celula(
        CamposDaCelula { ativa: true, chao: 600, objeto1: 9000, objeto2: 8000, interativo: true, ..Default::default() },
        k,
    );
    assert_eq!(c.camadas(), k);
    // os campos que já existiam não mudam
    let campos = c.campos();
    assert_eq!((campos.chao, campos.objeto1, campos.objeto2, campos.interativo), (600, 9000, 8000, true));
    let lida = Celula::de_texto(c.texto().as_bytes()).unwrap();
    assert_eq!(lida.camadas(), k);
}

fn mapa_sintetico() -> MapaClaro {
    let plano = |chao, o1, o2| CamposDaCelula {
        ativa: true,
        movimento: 4,
        altura: 7,
        inclinacao: 1,
        chao,
        objeto1: o1,
        objeto2: o2,
        ..Default::default()
    };
    let nada = CamadasDaCelula::default();
    // largura 3: linhas de 3 e 2 células (índices 0-2, 3-4, 5-7)
    let celulas = vec![
        celula(plano(10, 0, 0), nada),
        celula(plano(11, 0, 0), CamadasDaCelula { giro_do_chao: 1, chao_espelhado: true, ..nada }),
        celula(
            CamposDaCelula { inclinacao: 3, ..plano(12, 50, 0) },
            CamadasDaCelula { giro_do_chao: 1, giro_do_objeto1: 1, ..nada },
        ),
        celula(plano(10, 51, 0), CamadasDaCelula { giro_do_objeto1: 2, objeto1_espelhado: true, ..nada }),
        celula(
            CamposDaCelula { interativo: true, ..plano(10, 0, 70) },
            CamadasDaCelula { objeto2_espelhado: true, ..nada },
        ),
        celula(CamposDaCelula { ativa: false, ..plano(10, 50, 70) }, nada),
        celula(CamposDaCelula { altura: 8, ..plano(10, 0, 0) }, nada),
        celula(plano(0, 0, 0), nada),
    ];
    let mut campos = BTreeMap::new();
    campos.insert("backgroundNum".to_owned(), "5".to_owned());
    MapaClaro { id: 99, largura: 3, altura: 2, campos, celulas }
}

#[test]
fn pecas_do_mapa_seguem_as_regras_de_giro_inclinacao_e_ordem() {
    let pecas = pecas_do_mapa(&mapa_sintetico());
    let camadas: Vec<_> = pecas.iter().map(|p| (p.camada, p.celula, p.numero)).collect();
    use CamadaDoMapa::*;
    assert_eq!(
        camadas,
        vec![
            (Fundo, 0, 5),
            (Chao, 0, 10),
            (Chao, 1, 11),
            (Chao, 2, 12),
            (Chao, 3, 10),
            (Chao, 4, 10),
            (Chao, 6, 10),
            (Objeto1, 2, 50),
            (Objeto1, 3, 51),
            (Objeto2, 4, 70),
        ]
    );
    let p = |cam, cel| *pecas.iter().find(|p| p.camada == cam && p.celula == cel).unwrap();
    // chão girado um quarto e espelhado
    let g = p(Chao, 1);
    assert_eq!((g.giro, g.escala), (1, (-ESCALA_DO_GIRO.0, ESCALA_DO_GIRO.1)));
    // chão inclinado: parado no quadro da inclinação, sem giro; objeto em chão inclinado também não gira
    let i = p(Chao, 2);
    assert_eq!((i.giro, i.quadro_fixo), (0, Some(2)));
    assert_eq!(p(Objeto1, 2).giro, 0);
    // objeto 1 em chão plano: meia volta (sem troca de escala) e espelhado
    let o = p(Objeto1, 3);
    assert_eq!((o.giro, o.escala), (2, (-1.0, 1.0)));
    // objeto 2: espelhado, interativo, profundidade célula × 100
    let o2 = p(Objeto2, 4);
    assert_eq!((o2.escala, o2.interativo, o2.profundidade), ((-1.0, 1.0), true, 400));
    // posição: célula 4 é a 2ª da linha 1 (deslocada meia célula); célula 6 sobe 20 por nível acima de 7
    assert_eq!((o2.x, o2.y), (53.0 + 26.5, 13.5));
    assert_eq!((p(Chao, 6).x, p(Chao, 6).y), (53.0, 27.0 - 20.0));
}

#[test]
fn graficos_de_mapa_acham_a_folha_de_cada_peca() {
    let raiz = pasta("graficos");
    gravar_folha(&raiz.join("graficos-de-mapa/g1"), &folha_json("").replace("\"numero\":12", "\"numero\":10"));
    gravar_folha(&raiz.join("graficos-de-mapa/o1"), &folha_json("").replace("\"numero\":12", "\"numero\":70"));
    gravar_folha(&raiz.join("graficos-de-mapa/fundos/f1"), &folha_json("").replace("\"numero\":12", "\"numero\":5"));
    std::fs::create_dir_all(raiz.join("graficos-de-mapa/lixo")).unwrap();
    let g = GraficosDeMapa::abrir(&raiz).unwrap();
    assert_eq!((g.folhas.len(), g.quantos()), (3, 3));
    let pecas = pecas_do_mapa(&mapa_sintetico());
    let achadas: Vec<_> = pecas.iter().filter(|p| g.localizar(p).is_some()).map(|p| (p.camada, p.celula)).collect();
    use CamadaDoMapa::*;
    assert_eq!(achadas, vec![(Fundo, 0), (Chao, 0), (Chao, 3), (Chao, 4), (Chao, 6), (Objeto2, 4)]);
    let p = pecas.iter().find(|p| p.camada == Chao && p.celula == 3).unwrap();
    let (folha, anim) = g.localizar(p).unwrap();
    assert_eq!(anim.nome, "12");
    // âncora (2, 3) em zoom 2 = (1, 1,5) pixels do original
    assert_eq!(canto_na_tela(p, folha, anim), (p.x - 1.0, p.y - 1.5));
    std::fs::remove_dir_all(raiz).unwrap();
}

#[test]
fn efeito_e_leiaute() {
    let e = Efeito::ler(r#"{"formato":"efeito-1","tipo":"orientado","entradas":["origem","destino","nivel"],"sinais":[],"clipes_criados":[],"duracao_quadros":30}"#).unwrap();
    assert_eq!(e.comportamento, Comportamento::Orientado);
    assert_eq!(e.entradas, vec![Entrada::Origem, Entrada::Destino, Entrada::Nivel]);
    assert!(e.precisa_do_motor);
    assert_eq!(e.duracao_quadros, 30);
    let p = Efeito::ler(r#"{"formato":"efeito-1","tipo":"particulas","entradas":[],"sinais":["aleatorio","onEnterFrame"],"clipes_criados":["faisca"],"precisa_do_motor":true}"#).unwrap();
    assert_eq!((p.comportamento, p.clipes_criados.len()), (Comportamento::Particulas, 1));
    assert!(Efeito::ler(r#"{"formato":"efeito-1","tipo":"magia"}"#).is_err());

    let l = Leiaute::ler(r#"{"formato":"leiaute-1","tela":"Teste","quadros":1,"componentes":[
        {"nome":"btnOk","profundidade":3,"tipo":"Button","simbolo":9,"x":10,"y":20,"escala":[1,1],"caixa":[10,20,90,40],"largura":80,"altura":20},
        {"nome":null,"profundidade":1,"tipo":"forma","x":0,"y":0,"caixa":null,"largura":0,"altura":0}]}"#)
    .unwrap();
    assert_eq!(l.tela, "Teste");
    let b = l.componente("btnOk").unwrap();
    assert_eq!((b.tipo.as_str(), b.x, b.largura, b.caixa), ("Button", 10.0, 80.0, Some([10.0, 20.0, 90.0, 40.0])));
    assert_eq!(l.componentes[1].nome, None);
}

#[test]
fn documento_grava_campos_em_this() {
    // this.titulo = "Carta"; this.paginas = new Array(); this.paginas[0] = "um"
    let mut c = Codigo::new();
    c.texto("this").ler_variavel().texto("titulo").texto("Carta").gravar_membro();
    c.texto("this").ler_variavel().texto("paginas").inteiro(0).texto("Array").novo_objeto().gravar_membro();
    c.texto("this").ler_variavel().texto("paginas").ler_membro().inteiro(0).texto("um").gravar_membro();
    let mut m = Maquina::new();
    m.executar(&c.fim()).unwrap();
    let v = m.variaveis();
    assert_eq!(v["titulo"].como_texto(), Some("Carta"));
    let retro_dados::Valor::Lista(paginas) = &v["paginas"] else { panic!("paginas não é lista: {:?}", v["paginas"]) };
    assert_eq!(paginas[0].como_texto(), Some("um"));
}

#[test]
fn pacote_com_familias_falhas_e_completude() {
    let raiz = pasta("completude");
    let t = r#"{"formato":"pacote-1","versao_do_jogo":"1.39.8","gerado_em":"","recursos":[
      {"id":"figura/1","tipo":"figura","caminho":"figuras/1","origem":"clips/sprites/1.swf","familia":"figuras","estado":"convertido"},
      {"id":"figura/2","tipo":"figura","caminho":"figuras/2","origem":"clips/sprites/2.swf","familia":"figuras","estado":"falhou","motivo":"sem quadros"},
      {"id":"item/1/2","tipo":"item","caminho":"itens/1/2","origem":"clips/items/1/2.swf","familia":"itens","estado":"pendente"}]}"#;
    let p = Pacote::ler_indice(&raiz, t).unwrap();
    assert_eq!(p.recurso("figura/2").unwrap().estado, Estado::Falhou("sem quadros".into()));
    assert_eq!(p.pendentes().count(), 2);
    let c = p.completude();
    assert_eq!(c.len(), FAMILIAS.len());
    assert!(c.contains(&("figuras".to_owned(), 2, 1, 1)));
    assert!(c.contains(&("itens".to_owned(), 1, 0, 0)));
    std::fs::remove_dir_all(raiz).unwrap();
}
