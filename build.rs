//! Grava os metadados do executável (VERSIONINFO) num objeto COFF com uma seção
//! `.rsrc`, sem `rc.exe`/`windres` nem dependências. Serve para os ligadores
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

/// Objeto COFF x86_64 com um único recurso: RT_VERSION, id 1, pt-BR.
fn coff_with_resource(data: &[u8]) -> Vec<u8> {
    const DATA_ENTRY: u32 = 72;
    const DATA_START: u32 = 88;
    const SUBDIR: u32 = 0x8000_0000;

    let mut rsrc = Vec::new();
    // Três níveis (tipo, nome, idioma), cada um com uma só entrada.
    for (id, target) in [
        (16u32, SUBDIR | 24),
        (1, SUBDIR | 48),
        (u32::from(LANG_PT_BR), DATA_ENTRY),
    ] {
        rsrc.extend([0u8; 14]);
        rsrc.extend(1u16.to_le_bytes());
        rsrc.extend(id.to_le_bytes());
        rsrc.extend(target.to_le_bytes());
    }
    for field in [DATA_START, data.len() as u32, 0, 0] {
        rsrc.extend(field.to_le_bytes());
    }
    rsrc.extend_from_slice(data);
    pad4(&mut rsrc);

    let raw_at = 20 + 40;
    let reloc_at = raw_at + rsrc.len() as u32;
    let symbols_at = reloc_at + 10;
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
    out.extend(1u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0x4000_0040u32.to_le_bytes());
    out.extend(rsrc);
    // Realocação ADDR32NB: o endereço dos dados vira um RVA.
    out.extend(DATA_ENTRY.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(3u16.to_le_bytes());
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
    let windows_x64 = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64");
    if !windows_x64 {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").expect("versão do pacote");
    let object = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("version.o");
    fs::write(&object, coff_with_resource(&version_info(&version))).expect("gravar recurso");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
