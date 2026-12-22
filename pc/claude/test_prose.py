from prose import clean, redact, split
T = """## Xong rồi

Đã sửa **lỗi** trong `src/a.rs`, xem /home/b/x/src/main.rs.

```rust
fn secret() {}
```
| a | b |
|---|---|
- Kiểm thử: 108 đạt. Xem [trang](https://x.y/z)
password=hunter22

NÓI: Đã sửa xong lỗi, mọi kiểm thử đều đạt.
"""
first, body = split(T)
assert first == "Đã sửa xong lỗi, mọi kiểm thử đều đạt.", first
assert "fn secret" not in body and "|" not in body and "`" not in body and "NÓI" not in body, body
assert "main.rs" in body and "/home/b" not in body, body
assert "hunter22" not in body and "Xem trang" in body, body
assert split("Một câu. Hai câu.")[0] == "Một câu. Hai câu."
assert "abc" not in redact("sk-abcabcabcabcabcabcabc") and "[mã dài]" in redact("a1" * 20)
assert "PRIVATE" not in redact("-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n-----END OPENSSH PRIVATE KEY-----")
assert clean("a_b_c và snake_case giữ nguyên") == "a_b_c và snake_case giữ nguyên"
print("ok")
