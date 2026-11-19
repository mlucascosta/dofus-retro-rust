//! Conversores com uma pasta de jogo sintética (idioma, mapas e roteiros Lua montados aqui).

use retro_dados::destino::{idioma_de_json, MapaClaro};
use retro_dados::mapa::{self, CamposDaCelula, Celula};
use retro_dados::swf::escrita::{codigo_de_variaveis, montar_swf, Literal as L};
use retro_dados::swf::BLOCO_CODIGO;
use std::path::PathBuf;

fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("retro-conversor-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn idioma_vira_json() {
    let raiz = pasta("idioma");
    std::fs::create_dir_all(raiz.join("swf")).unwrap();
    std::fs::write(raiz.join("versions_xx.txt"), "&f=coisas,xx,3|faltando,xx,1").unwrap();
    let cod = codigo_de_variaveis(&[("VERSION", L::Inteiro(3)), ("C", L::Texto("valor sintético".into()))]);
    std::fs::write(raiz.join("swf/coisas_xx_3.swf"), montar_swf(6, true, &[(BLOCO_CODIGO, cod)])).unwrap();
    let saida = raiz.join("saida");
    let r = conversor::converter_idioma(&raiz, &saida).unwrap();
    assert_eq!(r.convertidos, 1);
    assert_eq!(r.faltaram.len(), 1);
    let a = idioma_de_json(&std::fs::read_to_string(saida.join("idioma/coisas_xx.json")).unwrap()).unwrap();
    assert_eq!(a.get("C").and_then(|v| v.como_texto()), Some("valor sintético"));
    std::fs::remove_dir_all(raiz).unwrap();
}

#[test]
fn mapas_viram_texto_claro() {
    let raiz = pasta("mapas");
    std::fs::create_dir_all(raiz.join("maps")).unwrap();
    std::fs::create_dir_all(raiz.join("lua/maps/regiao")).unwrap();
    let chave = "4b2531243a7e";
    let claro: String = (0..32u16)
        .map(|i| Celula::montar(&CamposDaCelula { ativa: true, movimento: 4, chao: i, ..Default::default() }).texto())
        .collect();
    for (id, com_chave) in [(5u32, true), (6, false)] {
        let cod = codigo_de_variaveis(&[
            ("id", L::Inteiro(id as i32)),
            ("width", L::Inteiro(5)),
            ("height", L::Inteiro(4)),
            ("musicId", L::Inteiro(2)),
            ("mapData", L::Texto(mapa::cifrar(&claro, chave).unwrap())),
        ]);
        std::fs::write(raiz.join(format!("maps/{id}_0101X.swf")), montar_swf(6, true, &[(BLOCO_CODIGO, cod)])).unwrap();
        if com_chave {
            let lua = format!("local map = MapDef(\n    {id},\n    \"0101\",\n    \"{chave}\",\n    \"...\")\n");
            std::fs::write(raiz.join(format!("lua/maps/regiao/{id}")), lua).unwrap();
        }
    }
    let saida = raiz.join("saida");
    let r = conversor::converter_mapas(&raiz.join("maps"), &raiz.join("lua"), &saida).unwrap();
    assert_eq!((r.convertidos, r.faltaram.len()), (1, 1));
    let m = MapaClaro::ler(&std::fs::read_to_string(saida.join("mapas/5_0101.txt")).unwrap()).unwrap();
    assert_eq!((m.id, m.celulas.len()), (5, 32));
    assert_eq!(m.campos.get("musicId").map(String::as_str), Some("2"));

    // o que faltou vem pronto da ferramentas externas e é importado com conferência
    let claros = raiz.join("claros");
    std::fs::create_dir_all(&claros).unwrap();
    std::fs::write(claros.join("6_0101.txt"), format!("id = 6\nwidth = 5\nheight = 4\nmapData = {claro}\n")).unwrap();
    std::fs::write(claros.join("7_0101.txt"), "id = 7\nwidth = 5\nheight = 4\nmapData = ???\n").unwrap();
    let r = conversor::importar_mapas_claros(&claros, &saida).unwrap();
    assert_eq!((r.convertidos, r.faltaram.len()), (1, 1));
    assert!(saida.join("mapas/6_0101.txt").exists());
    std::fs::remove_dir_all(raiz).unwrap();
}

#[test]
fn indice_cobre_todo_swf_e_todo_som() {
    use retro_dados::pacote::{Estado, Pacote, TipoDeRecurso};
    let raiz = pasta("indice");
    let cliente = raiz.join("cliente");
    for rel in
        ["loader.swf", "data/maps/5_0101X.swf", "clips/sprites/10.swf", "clips/items/16/300.swf", "audio/musics.swf"]
    {
        let p = cliente.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"FWS").unwrap();
    }
    let pacote = raiz.join("pacote");
    std::fs::create_dir_all(pacote.join("figuras/10")).unwrap();
    std::fs::write(pacote.join("figuras/10/folha.json"), "{}").unwrap();
    std::fs::create_dir_all(pacote.join("idioma")).unwrap();
    let audio = r#"{"formato":"idioma-1","variaveis":{"AUM":{"32":{"f":"m32.mp3","l":true,"v":90}},"AUE":{"7":{"f":"e7.mp3","l":false,"v":100}}}}"#;
    std::fs::write(pacote.join("idioma/audio_xx.json"), audio).unwrap();
    let r = conversor::gerar_indice(&cliente, &pacote, "xx").unwrap();
    let p = Pacote::abrir(&pacote).unwrap();
    // 4 SWF (o de áudio entra pelos sons) + 1 idioma + 2 sons
    assert_eq!(p.recursos.len(), 7, "{:?}", p.recursos);
    assert_eq!(r.convertidos, 2);
    assert_eq!(p.recurso("figura/10").unwrap().estado, Estado::Convertido);
    assert_eq!(p.recurso("item/16/300").unwrap().caminho, "itens/16/300");
    assert_eq!(p.recurso("item/16/300").unwrap().familia, "itens");
    assert_eq!(p.recurso("programa/loader").unwrap().tipo, TipoDeRecurso::Interface);
    assert_eq!(p.recurso("programa/loader").unwrap().familia, "programa");
    let m = p.recurso("musica/32").unwrap();
    assert!(m.laco && m.volume == 90 && m.caminho == "sons/musicas/m32.mp3" && m.estado == Estado::Pendente);
    assert_eq!(p.recurso("efeito_sonoro/7").unwrap().tipo, TipoDeRecurso::EfeitoSonoro);
    std::fs::remove_dir_all(raiz).unwrap();
}

#[test]
fn destino_de_cada_familia() {
    let casos = [
        ("data/maps/5_0101X.swf", "mapa/5_0101", "mapas/5_0101.txt", "mapas"),
        ("clips/sprites/chevauchor/10.swf", "figura/chevauchor/10", "figuras/chevauchor/10", "figuras"),
        ("clips/items/16/300.swf", "item/16/300", "itens/16/300", "itens"),
        ("clips/spells/icons/3.swf", "feitico/icons/3", "feiticos/icons/3", "feiticos"),
        ("clips/artworks/big/7.swf", "ilustracao/big/7", "ilustracoes/big/7", "ilustracoes_big"),
        ("clips/artworks/faces/7.swf", "ilustracao/faces/7", "ilustracoes/faces/7", "ilustracoes_outras"),
        ("clips/gfx/g1.swf", "grafico_de_mapa/g1", "graficos-de-mapa/g1", "graficos_de_mapa"),
        ("clips/maps/3.swf", "grafico_de_mapa/fundos/3", "graficos-de-mapa/fundos/3", "graficos_de_mapa"),
        ("clips/ground.swf", "interface/clips/ground", "interface/clips/ground", "clips_soltos"),
        ("clips/emblems/up/1.swf", "interface/clips/emblems/up/1", "interface/clips/emblems/up/1", "emblemas"),
        ("clips/auras/1.swf", "interface/clips/auras/1", "interface/clips/auras/1", "icones"),
        ("clips/cinematics/2.swf", "interface/clips/cinematics/2", "interface/clips/cinematics/2", "cinematicas"),
        ("data/docs/de_1_2.swf", "documento/de_1_2", "documentos/de_1_2.json", "documentos"),
        ("data/docs/swf/25.swf", "interface/data/docs/swf/25", "interface/data/docs/swf/25", "documentos"),
        ("data/tutorials/1_7.swf", "tutorial/1_7", "tutoriais/1_7.json", "tutoriais"),
        ("modules/core.swf", "programa/core", "interface/programa/core", "programa"),
    ];
    for (rel, id, caminho, familia) in casos {
        let d = conversor::destino_do_swf(rel).unwrap();
        assert_eq!((d.id.as_str(), d.caminho.as_str(), d.familia), (id, caminho, familia), "{rel}");
        assert!(retro_dados::pacote::FAMILIAS.contains(&d.familia));
    }
    assert!(conversor::destino_do_swf("audio/musics.swf").is_none());
    assert!(conversor::destino_do_swf("data/lang/x.swf").is_none());
}

#[test]
fn documentos_viram_json_e_falhas_entram_no_indice() {
    use retro_dados::swf::escrita::{montar_swf, Codigo};
    use retro_dados::swf::BLOCO_CODIGO;
    let raiz = pasta("documentos");
    let cliente = raiz.join("cliente");
    std::fs::create_dir_all(cliente.join("data/docs")).unwrap();
    std::fs::create_dir_all(cliente.join("data/tutorials")).unwrap();
    std::fs::create_dir_all(cliente.join("clips/items/1")).unwrap();
    let mut c = Codigo::new();
    c.texto("this").ler_variavel().texto("title").texto("Carta inventada").gravar_membro();
    std::fs::write(cliente.join("data/docs/xx_1_0.swf"), montar_swf(6, false, &[(BLOCO_CODIGO, c.fim())])).unwrap();
    let mut c = Codigo::new();
    c.texto("this").ler_variavel().texto("mapID").inteiro(7).gravar_membro();
    std::fs::write(cliente.join("data/tutorials/1_0.swf"), montar_swf(6, false, &[(BLOCO_CODIGO, c.fim())])).unwrap();
    std::fs::write(cliente.join("clips/items/1/2.swf"), b"FWS").unwrap();
    let pacote = raiz.join("pacote");
    let r = conversor::converter_documentos(&cliente, &pacote).unwrap();
    assert_eq!((r.convertidos, r.faltaram.len()), (2, 0));
    let doc = std::fs::read_to_string(pacote.join("documentos/xx_1_0.json")).unwrap();
    let doc = retro_dados::destino::documento_de_json(&doc).unwrap();
    assert_eq!(doc.variaveis["title"].como_texto(), Some("Carta inventada"));
    // o conversor da ferramentas externas registrou uma falha no item
    std::fs::create_dir_all(pacote.join("_conversao")).unwrap();
    std::fs::write(
        pacote.join("_conversao/itens.jsonl"),
        "{\"id\": \"item/1/2\", \"estado\": \"falhou\", \"motivo\": \"sem quadros\"}\n",
    )
    .unwrap();
    conversor::gerar_indice(&cliente, &pacote, "xx").unwrap();
    let p = retro_dados::pacote::Pacote::abrir(&pacote).unwrap();
    assert_eq!(p.recurso("tutorial/1_0").unwrap().estado, retro_dados::pacote::Estado::Convertido);
    assert_eq!(p.recurso("item/1/2").unwrap().estado, retro_dados::pacote::Estado::Falhou("sem quadros".into()));
    let tabela = conversor::tabela_de_completude(&pacote).unwrap();
    assert!(tabela.lines().any(|l| l.starts_with("documentos") && l.contains(" 1 ")), "{tabela}");
    assert!(tabela.lines().any(|l| l.starts_with("itens") && l.contains(" 1 ")), "{tabela}");
    std::fs::remove_dir_all(raiz).unwrap();
}
