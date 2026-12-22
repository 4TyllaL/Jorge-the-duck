//! Grava o ícone e os metadados do executável (VERSIONINFO) num objeto COFF
//! com uma seção `.rsrc`, sem `rc.exe`/`windres` nem dependências. Serve para os ligadores
//! GNU e MSVC.

use std::{env, fs, path::PathBuf};

const PRODUCT: &str = "Jorge the Duck";
const LANG_PT_BR: u16 = 0x0416;
const CODEPAGE_UNICODE: u16 = 0x04B0;

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn pad4(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}

/// Um nó do VERSIONINFO: cabeçalho, chave, valor e filhos alinhados em 4 bytes.
fn block(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend(value_len.to_le_bytes());
    out.extend(u16::from(text).to_le_bytes());
    out.extend(utf16z(key));
    pad4(&mut out);
    out.extend_from_slice(value);
    for child in children {
        pad4(&mut out);
        out.extend_from_slice(child);
    }
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}

fn version_info(version: &str) -> Vec<u8> {
    let mut parts = version.split(['.', '-']).map(|p| p.parse().unwrap_or(0u32));
    let mut next = || parts.next().unwrap_or(0);
    let ms = (next() << 16) | next();
    let ls = next() << 16;
    let fixed: Vec<u8> = [
        0xFEEF_04BD, // assinatura
        0x0001_0000, // versão da estrutura
        ms,
        ls,
        ms,
        ls,
        0x3F,    // máscara de flags
        0,       // flags
        0x40004, // Windows NT
        1,       // aplicativo
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();

    let strings: Vec<Vec<u8>> = [
        ("CompanyName", "NT Studio"),
        ("FileDescription", PRODUCT),
        ("FileVersion", version),
        ("InternalName", "jorge-the-duck"),
        ("OriginalFilename", "jorge-the-duck.exe"),
        ("ProductName", PRODUCT),
        ("ProductVersion", version),
        ("Comments", "Bro, it's just a duck."),
    ]
    .into_iter()
    .map(|(key, value)| {
        let wide = utf16z(value);
        block(key, &wide, (wide.len() / 2) as u16, true, &[])
    })
    .collect();

    let table = block(
        &format!("{LANG_PT_BR:04X}{CODEPAGE_UNICODE:04X}"),
        &[],
        0,
        true,
        &strings,
    );
    let translation: Vec<u8> = [LANG_PT_BR, CODEPAGE_UNICODE]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    block(
        "VS_VERSION_INFO",
        &fixed,
        fixed.len() as u16,
        false,
        &[
            block("StringFileInfo", &[], 0, true, &[table]),
            block(
                "VarFileInfo",
                &[],
                0,
                true,
                &[block("Translation", &translation, 4, false, &[])],
            ),
        ],
    )
}

const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const RT_VERSION: u32 = 16;

struct Resource {
    kind: u32,
    id: u32,
    data: Vec<u8>,
}

/// Divide um `.ico` nos recursos que o Windows espera: uma imagem por
/// `RT_ICON` e um `RT_GROUP_ICON` de id 1 apontando para elas.
fn icon_resources(ico: &[u8]) -> Vec<Resource> {
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let dword = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
    let count = usize::from(word(4));
    let mut group = ico[..6].to_vec();
    let mut out = Vec::new();
    for i in 0..count {
        let entry = 6 + 16 * i;
        let (size, at) = (dword(entry + 8) as usize, dword(entry + 12) as usize);
        let id = i as u16 + 1;
        group.extend_from_slice(&ico[entry..entry + 12]);
        group.extend(id.to_le_bytes());
        out.push(Resource {
            kind: RT_ICON,
            id: id.into(),
            data: ico[at..at + size].to_vec(),
        });
    }
    out.push(Resource {
        kind: RT_GROUP_ICON,
        id: 1,
        data: group,
    });
    out
}

/// Cabeçalho de um diretório de recursos com `entries` itens numerados.
fn directory(rsrc: &mut Vec<u8>, entries: usize) {
    rsrc.extend([0u8; 14]);
    rsrc.extend((entries as u16).to_le_bytes());
}

fn entry(rsrc: &mut Vec<u8>, id: u32, target: u32) {
    rsrc.extend(id.to_le_bytes());
    rsrc.extend(target.to_le_bytes());
}

/// Objeto COFF x86_64 com os recursos em pt-BR, ordenados por tipo e id.
fn coff_with_resources(items: &[Resource]) -> Vec<u8> {
    const SUBDIR: u32 = 0x8000_0000;
    let mut kinds: Vec<(u32, usize)> = Vec::new();
    for item in items {
        match kinds.last_mut() {
            Some((kind, n)) if *kind == item.kind => *n += 1,
            _ => kinds.push((item.kind, 1)),
        }
    }

    // Três níveis (tipo, id, idioma), depois as entradas de dados e os dados.
    let names_at = 16 + 8 * kinds.len();
    let langs_at = names_at + 16 * kinds.len() + 8 * items.len();
    let entries_at = langs_at + 24 * items.len();
    let mut data_at = entries_at + 16 * items.len();

    let mut rsrc = Vec::new();
    directory(&mut rsrc, kinds.len());
    let mut at = names_at;
    for &(kind, n) in &kinds {
        entry(&mut rsrc, kind, SUBDIR | at as u32);
        at += 16 + 8 * n;
    }
    let mut index = 0;
    for &(_, n) in &kinds {
        directory(&mut rsrc, n);
        for item in &items[index..index + n] {
            entry(&mut rsrc, item.id, SUBDIR | (langs_at + 24 * index) as u32);
            index += 1;
        }
    }
    for i in 0..items.len() {
        directory(&mut rsrc, 1);
        entry(&mut rsrc, LANG_PT_BR.into(), (entries_at + 16 * i) as u32);
    }
    for item in items {
        for field in [data_at as u32, item.data.len() as u32, 0, 0] {
            rsrc.extend(field.to_le_bytes());
        }
        data_at += item.data.len().next_multiple_of(4);
    }
    for item in items {
        rsrc.extend_from_slice(&item.data);
        pad4(&mut rsrc);
    }

    let raw_at = 20 + 40;
    let reloc_at = raw_at + rsrc.len() as u32;
    let symbols_at = reloc_at + 10 * items.len() as u32;
    let mut out = Vec::new();
    // Cabeçalho do arquivo.
    out.extend(0x8664u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(symbols_at.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    out.extend([0u8; 4]);
    // Cabeçalho da seção.
    out.extend(b".rsrc\0\0\0");
    for field in [0, 0, rsrc.len() as u32, raw_at, reloc_at, 0] {
        out.extend(field.to_le_bytes());
    }
    out.extend((items.len() as u16).to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0x4000_0040u32.to_le_bytes());
    out.extend(rsrc);
    // Realocações ADDR32NB: o endereço de cada dado vira um RVA.
    for i in 0..items.len() {
        out.extend(((entries_at + 16 * i) as u32).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(3u16.to_le_bytes());
    }
    // Símbolo da seção e tabela de textos vazia.
    out.extend(b".rsrc\0\0\0");
    out.extend(0u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend([3, 0]);
    out.extend(4u32.to_le_bytes());
    out
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/jorge.ico");
    let windows_x64 = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64");
    if !windows_x64 {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").expect("versão do pacote");
    let object = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("version.o");
    let ico = fs::read("assets/jorge.ico").expect("assets/jorge.ico");
    let mut items = icon_resources(&ico);
    items.push(Resource {
        kind: RT_VERSION,
        id: 1,
        data: version_info(&version),
    });
    fs::write(&object, coff_with_resources(&items)).expect("gravar recurso");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
