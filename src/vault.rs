//! Current-user DPAPI. Only labels are listed. Fill a single password on request.
use crate::get;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

#[derive(Serialize, Deserialize)]
struct Entry {
    id: u64,
    label: String,
    password: String,
    #[serde(default)]
    archive: String,
}

fn protect(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI owns the result until LocalFree. Never opt into machine-wide decryption.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        ensure!(
            ok != 0 && !output.pbData.is_null(),
            "无法处理密码库，请使用保存密码时的 Windows 账户"
        );
        let slice = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let bytes = slice.to_vec();
        for b in slice {
            std::ptr::write_volatile(b, 0);
        }
        LocalFree(output.pbData.cast());
        Ok(bytes)
    }
}
pub fn request(dir: &Path, v: &Value) -> Result<Value> {
    let op = get(v, "op");
    let path = dir.join("passwords.dat");
    let write = matches!(op, "vaultSave" | "vaultDelete");
    let _lock = if write {
        let file = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("passwords.lock"))?;
        file.try_lock().context("密码库正在使用，请重试")?;
        Some(file)
    } else {
        None
    };
    let mut entries: Vec<Entry> = if path.try_exists()? {
        serde_json::from_slice(&protect(&fs::read(&path)?, false)?).context("密码库读取失败")?
    } else {
        vec![]
    };
    let id = v["id"].as_u64().unwrap_or(0);
    let key = get(v, "key");
    match op {
        "vaultFill" => {
            let e = entries
                .iter()
                .find(|e| e.id == id)
                .context("密码条目已移除")?;
            return Ok(json!({"type":"filled","password":e.password,"id":id,"seq":v["seq"]}));
        }
        "vaultDelete" => entries.retain(|e| e.id != id),
        "vaultSave" => {
            let label = get(v, "label").trim();
            let password = get(v, "password");
            ensure!(
                !password.is_empty()
                    && password.len() <= 512
                    && !password.contains(['\r', '\n', '\0']),
                "请输入有效密码（最多 512 字节）"
            );
            ensure!(
                !label.is_empty() && label.chars().count() <= 255,
                "请填写密码名称（最多 255 字）"
            );
            let found = entries.iter_mut().find(|e| {
                if id != 0 {
                    e.id == id
                } else {
                    !key.is_empty() && key == e.archive
                }
            });
            if let Some(e) = found {
                e.label = label.into();
                e.password = password.into();
            } else {
                ensure!(id == 0, "密码条目已移除");
                ensure!(entries.len() < 500, "最多保存 500 条密码");
                // A stale editor in a second window must not target a newly added item.
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_micros() as u64;
                let id = now.max(entries.iter().map(|e| e.id).max().unwrap_or(0) + 1);
                entries.push(Entry {
                    id,
                    label: label.into(),
                    password: password.into(),
                    archive: key.into(),
                });
            }
        }
        "vaultList" => {}
        _ => anyhow::bail!("无效的密码操作"),
    }
    if write {
        let encrypted = protect(&serde_json::to_vec(&entries)?, true)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(&encrypted)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
    }
    let items = entries
        .iter()
        .map(|e| json!({"id":e.id,"label":e.label,"matched":!key.is_empty() && e.archive==key}))
        .collect::<Vec<_>>();
    Ok(json!({"type":"vault","items":items,"seq":v["seq"],"changed":write}))
}

#[test]
fn encrypted_roundtrip_and_scoped_fill() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let run = |v| request(dir.path(), &v);
    let item = json!({"op":"vaultSave","label":"示例","key":"a.zip","password":"test-secret-唯一"});
    let saved = run(item.clone())?;
    let id = &saved["items"][0]["id"];
    assert!(saved["items"][0]["matched"] == true && !saved.to_string().contains("test-secret"));
    let path = dir.path().join("passwords.dat");
    assert!(!String::from_utf8_lossy(&fs::read(&path)?).contains("test-secret"));
    assert_eq!(
        run(json!({"op":"vaultFill","id":id}))?["password"],
        item["password"]
    );
    run(json!({"op":"vaultSave","id":id,"label":"新","password":"second"}))?;
    assert_eq!(
        run(json!({"op":"vaultFill","id":id}))?["password"],
        "second"
    );
    assert_eq!(
        run(json!({"op":"vaultList","key":"b.zip"}))?["items"][0]["matched"],
        false
    );
    assert_eq!(
        run(json!({"op":"vaultDelete","id":id}))?["items"],
        json!([])
    );
    run(item.clone())?;
    assert!(run(json!({"op":"vaultFill","id":id})).is_err());
    fs::write(&path, b"damaged")?;
    assert!(run(item).is_err());
    assert_eq!(fs::read(path)?, b"damaged");
    Ok(())
}
