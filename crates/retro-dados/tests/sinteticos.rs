//! Testes com arquivos sintéticos gerados aqui mesmo (nada do jogo).

use retro_dados::avm1::{variaveis_do_arquivo, Maquina};
use retro_dados::idioma::{ler_versoes, ArquivoDeIdioma};
use retro_dados::mapa::{self, ArquivoDeMapa, CamposDaCelula, Celula};
use retro_dados::swf::escrita::{codigo_de_variaveis, montar_swf, Codigo, Literal as L};
use retro_dados::swf::{ArquivoSwf, BLOCO_CODIGO};
use retro_dados::{ErroDeDados, Valor};

#[test]
fn swf_ida_e_volta_com_e_sem_compressao() {
    let grande = vec![7u8; 300];
    for comprimir in [false, true] {
        let b = montar_swf(6, comprimir, &[(9, vec![1, 2, 3]), (BLOCO_CODIGO, grande.clone())]);
        let a = ArquivoSwf::ler(&b).unwrap();
        assert_eq!(a.versao, 6);
        assert_eq!(a.comprimido, comprimir);
        let blocos: Vec<_> = a.blocos().map(Result::unwrap).collect();
        assert_eq!(blocos.len(), 3);
        assert_eq!((blocos[0].tipo, blocos[0].dados), (9, &[1u8, 2, 3][..]));
        assert_eq!((blocos[1].tipo, blocos[1].dados.len()), (BLOCO_CODIGO, 300));
        assert_eq!(blocos[2].tipo, 0);
    }
}

#[test]
fn swf_invalidos() {
    assert!(matches!(ArquivoSwf::ler(b"PNG\x01\x02\x03\x04\x05\x06"), Err(ErroDeDados::NaoESwf)));
    assert!(matches!(ArquivoSwf::ler(b"ZWS\x0d\0\0\0\0\0"), Err(ErroDeDados::CompressaoNaoSuportada)));
    let mut b = montar_swf(6, false, &[(BLOCO_CODIGO, vec![0; 100])]);
    b.truncate(b.len() - 50);
    let a = ArquivoSwf::ler(&b).unwrap();
    assert!(a.blocos().any(|r| r.is_err()));
}

#[test]
fn codigo_com_constantes_objetos_e_listas() {
    // T = new Object(); T[5] = {n: "Nome " + "cinco", l: [1, 2.5, true]}; T["x"] = null; V = 3
    let mut c = Codigo::new();
    c.constantes(&["T", "n", "l"]);
    c.empilhar(&[L::Constante(0), L::Inteiro(0), L::Texto("Object".into())]).novo_objeto().gravar_variavel();
    c.empilhar(&[L::Constante(0)]).ler_variavel();
    c.inteiro(5);
    c.empilhar(&[L::Constante(1), L::Texto("Nome ".into()), L::Texto("cinco".into())]).somar();
    c.empilhar(&[L::Constante(2), L::Booleano(true), L::Numero(2.5), L::Inteiro(1), L::Inteiro(3)]).montar_lista();
    c.inteiro(2).montar_objeto().gravar_membro();
    c.empilhar(&[L::Constante(0)]).ler_variavel().texto("x").empilhar(&[L::Nulo]).gravar_membro();
    c.texto("V").inteiro(3).gravar_variavel();
    let mut m = Maquina::new();
    m.executar(&c.fim()).unwrap();
    let v = m.variaveis();
    let t = &v["T"];
    let cinco = t.campo("5").unwrap();
    assert_eq!(cinco.campo("n"), Some(&Valor::Texto("Nome cinco".into())));
    assert_eq!(
        cinco.campo("l").and_then(Valor::como_lista),
        Some(&[Valor::Inteiro(1), Valor::Numero(2.5), Valor::Booleano(true)][..])
    );
    assert_eq!(t.campo("x"), Some(&Valor::Nulo));
    assert_eq!(v["V"], Valor::Inteiro(3));
}

#[test]
fn chamada_de_metodo_nao_desequilibra_a_pilha() {
    // System.security.allowDomain("x"); A = 1
    let mut c = Codigo::new();
    c.texto("x").inteiro(1).texto("System").ler_variavel().texto("security").ler_membro().texto("allowDomain");
    c.0.push(0x52);
    c.descartar();
    c.texto("A").inteiro(1).gravar_variavel();
    let mut m = Maquina::new();
    m.executar(&c.fim()).unwrap();
    assert_eq!(m.variaveis()["A"], Valor::Inteiro(1));
}

#[test]
fn instrucao_fora_do_conjunto_da_erro() {
    let mut c = Codigo::new();
    c.inteiro(1);
    c.0.extend_from_slice(&[0x99, 2, 0, 0, 0]); // salto
    assert!(matches!(Maquina::new().executar(&c.fim()), Err(ErroDeDados::InstrucaoNaoSuportada(0x99))));
}

fn idioma_sintetico() -> Vec<u8> {
    let mut c = Codigo::new();
    c.texto("VERSION").inteiro(42).gravar_variavel();
    c.texto("FILE_BEGIN").empilhar(&[L::Booleano(true)]).gravar_variavel();
    c.texto("Q").inteiro(0).texto("Object").novo_objeto().gravar_variavel();
    for (id, nome) in [(1, "Primeira"), (2, "Segunda")] {
        c.texto("Q").ler_variavel().inteiro(id);
        c.texto("n").texto(nome).texto("v").inteiro(id * 10).inteiro(2).montar_objeto().gravar_membro();
    }
    c.texto("FILE_END").empilhar(&[L::Booleano(true)]).gravar_variavel();
    montar_swf(6, true, &[(BLOCO_CODIGO, c.fim())])
}

#[test]
fn arquivo_de_idioma() {
    let a = ArquivoDeIdioma::ler(&idioma_sintetico()).unwrap();
    assert_eq!(a.versao(), Some(42));
    let dados: Vec<_> = a.dados().map(|(k, _)| k.as_str()).collect();
    assert_eq!(dados, ["Q"]);
    let q = a.get("Q").unwrap().como_objeto().unwrap();
    assert_eq!(q.len(), 2);
    assert_eq!(q["2"].campo("n"), Some(&Valor::Texto("Segunda".into())));
    assert_eq!(q["2"].campo("v").and_then(Valor::como_inteiro), Some(20));
}

#[test]
fn lista_de_versoes() {
    let v = ler_versoes("&f=items,pt,1169|classes,pt,1166|quebrado|maps,pt,x\n");
    assert_eq!(v.len(), 2);
    assert_eq!(v[1].nome_do_arquivo(), "classes_pt_1166.swf");
}

/// Chave sintética em hexadecimal; contém "%41" para exercitar o desescape da chave.
const CHAVE: &str = "4b2531243a7e254137716c5a7a2f5d4c2d2b";

fn celulas_sinteticas(n: usize) -> Vec<CamposDaCelula> {
    (0..n)
        .map(|i| CamposDaCelula {
            ativa: i % 7 != 0,
            linha_de_visao: i % 3 != 0,
            movimento: if i % 5 == 0 { 0 } else { 4 },
            altura: (7 + i % 3) as u8,
            inclinacao: (i % 2) as u8,
            chao: (i * 37 % 2048) as u16,
            objeto1: (i * 101 % 16384) as u16,
            objeto2: (i * 13 % 16384) as u16,
            interativo: i % 11 == 0,
        })
        .collect()
}

#[test]
fn celula_ida_e_volta() {
    for c in celulas_sinteticas(500) {
        let cel = Celula::montar(&c);
        assert_eq!(cel.campos(), c);
        assert_eq!(Celula::de_texto(cel.texto().as_bytes()).unwrap(), cel);
    }
}

#[test]
fn decifrar_e_cifrar() {
    let claro: String = celulas_sinteticas(40).iter().map(|c| Celula::montar(c).texto()).collect();
    let cif = mapa::cifrar(&claro, CHAVE).unwrap();
    assert!(cif.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_ne!(cif, claro);
    assert_eq!(mapa::decifrar(&cif, CHAVE).unwrap(), claro);
    // chave com número ímpar de dígitos também é aceita
    let cif2 = mapa::cifrar(&claro, "abc").unwrap();
    assert_eq!(mapa::decifrar(&cif2, "abc").unwrap(), claro);
    // chave errada: aparece caractere fora do alfabeto
    assert!(matches!(mapa::decifrar(&cif, "00112233"), Err(ErroDeDados::ForaDoAlfabeto { .. })));
    assert!(matches!(mapa::decifrar("zz", CHAVE), Err(ErroDeDados::NaoEHexadecimal(0))));
}

fn mapa_sintetico(largura: u32, altura: u32) -> (Vec<u8>, Vec<CamposDaCelula>) {
    let n = (largura * altura + (largura - 1) * (altura - 1)) as usize;
    let campos = celulas_sinteticas(n);
    let claro: String = campos.iter().map(|c| Celula::montar(c).texto()).collect();
    let cod = codigo_de_variaveis(&[
        ("id", L::Inteiro(777)),
        ("width", L::Inteiro(largura as i32)),
        ("height", L::Inteiro(altura as i32)),
        ("backgroundNum", L::Inteiro(12)),
        ("ambianceId", L::Inteiro(0)),
        ("musicId", L::Inteiro(3)),
        ("bOutdoor", L::Booleano(true)),
        ("capabilities", L::Inteiro(98)),
        ("mapData", L::Texto(mapa::cifrar(&claro, CHAVE).unwrap())),
        ("canAggro", L::Booleano(true)),
    ]);
    (montar_swf(6, true, &[(9, vec![0, 0, 0]), (BLOCO_CODIGO, cod)]), campos)
}

#[test]
fn arquivo_de_mapa_completo() {
    let (bytes, campos) = mapa_sintetico(15, 17);
    let m = ArquivoDeMapa::ler(&bytes).unwrap();
    assert_eq!((m.id, m.largura, m.altura, m.fundo, m.musica, m.capacidades), (777, 15, 17, 12, 3, 98));
    assert!(m.ao_ar_livre);
    assert_eq!(m.variaveis.get("canAggro"), Some(&Valor::Booleano(true)));
    let cels = m.celulas(CHAVE).unwrap();
    assert_eq!(cels.len() as u32, m.celulas_esperadas());
    assert_eq!(cels.len(), 479);
    assert!(cels.iter().zip(&campos).all(|(c, e)| c.campos() == *e));
    let andaveis = cels.iter().filter(|c| c.andavel()).count();
    assert_eq!(andaveis, campos.iter().filter(|c| c.ativa && c.movimento > 0).count());
}

#[test]
fn mapa_sem_dados_da_erro() {
    let b = montar_swf(6, false, &[(BLOCO_CODIGO, codigo_de_variaveis(&[("id", L::Inteiro(1))]))]);
    assert!(matches!(ArquivoDeMapa::ler(&b), Err(ErroDeDados::CampoAusente("width"))));
    let swf = ArquivoSwf::ler(&b).unwrap();
    assert_eq!(variaveis_do_arquivo(&swf).unwrap()["id"], Valor::Inteiro(1));
}

#[test]
fn posicoes_na_tela() {
    // largura 15: linha 0 tem 15 células, linha 1 tem 14 deslocadas meia célula
    assert_eq!(mapa::posicao_na_tela(0, 15, 7), (0.0, 0.0));
    assert_eq!(mapa::posicao_na_tela(14, 15, 7), (14.0 * 53.0, 0.0));
    assert_eq!(mapa::posicao_na_tela(15, 15, 7), (26.5, 13.5));
    assert_eq!(mapa::posicao_na_tela(29, 15, 7), (2.0 * 13.5 * 0.0, 27.0));
    assert_eq!(mapa::posicao_na_tela(29, 15, 8), (0.0, 7.0));
}
