# 检测码规格 v1

状态：草案 · 2026-12-06

本规格定义检测码的文本形式、密钥派生、容器格式、加密和两种传递形态。签发服务（TypeScript）和内核（Rust）各有一份实现，用 `spec/test-vectors/checkcode-v1.json` 保证一致。

记号：`||` 表示字节拼接。字符串常量都是 ASCII 字节，不带结尾的零，除非写明。

## 1. 检测码

- 检测码是 80 位随机数，即 10 个字节，记作 `code_bytes`。
- 文本形式是 16 个 Crockford Base32 字符，字母表为 `0123456789ABCDEFGHJKMNPQRSTVWXYZ`。高位在前。
- 显示时分 4 组，用连字符隔开：`XXXX-XXXX-XXXX-XXXX`。
- 读入时先规范化：去掉空白和连字符，转大写，`O` 视为 `0`，`I` 和 `L` 视为 `1`。规范化后必须正好 16 个字母表内的字符，否则报 `code.invalid_format`。

检测码没有校验位。输错的码会在取回或解密时失败。

## 2. 密钥派生

用 HKDF-SHA256，`salt = "NPP-CODE-V1"`，`ikm = code_bytes`。

| 输出 | `info` | 长度 | 用途 |
| --- | --- | --- | --- |
| `lookup_id` | `"lookup"` | 16 字节 | 短码形态下向平台查询密文。传输时写成 32 位小写十六进制 |
| `enc_key` | `"enc"` | 32 字节 | AES-256-GCM 密钥 |
| `nonce` | `"nonce"` | 12 字节 | AES-256-GCM 随机数。每个检测码只加密一次，所以可以由检测码派生 |

平台只保存 `lookup_id` 和密文。从 `lookup_id` 推不出 `enc_key`。

## 3. 容器

容器是签名后的配置，明文布局如下：

| 偏移 | 长度 | 字段 | 说明 |
| --- | --- | --- | --- |
| 0 | 4 | `magic` | `"NPC1"` |
| 4 | 1 | `flags` | v1 必须为 0。第 0 位预留给载荷压缩 |
| 5 | 4 | `key_id` | 平台公钥（32 字节）的 SHA-256 的前 4 个字节 |
| 9 | 64 | `signature` | Ed25519 签名 |
| 73 | 其余 | `payload` | 配置，UTF-8 编码的 JSON，见第 6 节 |

签名的消息是：

```
"NPP-CONFIG-V1" || 0x00 || flags || key_id || payload
```

签名覆盖的是传输的原始字节，不需要对 JSON 做规范化。客户端必须先验签，再解析 JSON。

`payload` 不超过 16384 字节。

## 4. 密文

```
blob = 0x01 || AES-256-GCM(key = enc_key, nonce = nonce, aad = "NPP-BLOB-V1", plaintext = 容器)
```

AES-GCM 的输出是密文后接 16 字节认证标签。开头的 `0x01` 是密文格式版本。

## 5. 传递形态

### 5.1 链接或二维码

```
https://<任意主机>/c/<base64url(blob)，不带填充>#<检测码>
```

- 客户端只解析路径最后一段和 `#` 之后的部分，忽略主机名。这样链接可以挂在任何镜像域名下。
- 也接受自定义协议：`netpathproof://c/<blob>#<检测码>`。
- `#` 之后的部分不会被浏览器发给服务器。只拿到路径的一方看不到配置。
- 二维码的内容就是这条链接。
- 这种形态不联网，因此不能强制一次性使用。

### 5.2 短码

用户只输入 16 位检测码。客户端派生 `lookup_id`，向平台取回 `blob`：

```
POST <平台>/v1/redeem
{"lookup_id": "<32 位十六进制>", "device_id": "<客户端生成的随机标识>"}
```

| 状态码 | 含义 | 客户端错误码 |
| --- | --- | --- |
| 200 | 返回 `{"blob": "<base64url>"}`。平台把该码标记为已使用，并绑定 `device_id`。同一设备重复请求仍返回 200 | |
| 404 | 没有这个码 | `code.not_found` |
| 409 | 已被另一台设备使用 | `code.already_used` |
| 410 | 已过期或已作废 | `code.expired` |

平台不可达时报 `code.platform_unavailable`，并提示用户向服务商索要链接或二维码。

## 6. 配置

```json
{
  "v": 1,
  "id": "c_3f9a1c0e7b2d4a68",
  "iat": 1796550000,
  "exp": 1797154800,
  "issuer": {
    "id": "sp_demo",
    "name": { "en": "Example Games", "zh-Hans": "示例游戏" }
  },
  "purpose": { "en": "Diagnose connection problems with our game servers." },
  "report": { "email": "netops@example.com" },
  "tasks": [
    { "kind": "dns", "host": "game.example.com" },
    { "kind": "tcp", "host": "game.example.com", "port": 443, "count": 5 }
  ]
}
```

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `v` | 是 | 配置版本，固定为 1 |
| `id` | 是 | 检测码编号。可以公开，会写进报告 |
| `iat`、`exp` | 是 | 签发时间和过期时间，Unix 秒。过期后客户端拒绝执行 |
| `issuer.id` | 是 | 服务商编号 |
| `issuer.name` | 是 | 服务商显示名称，多语言文本 |
| `purpose` | 否 | 展示给用户的说明，多语言文本 |
| `report.email` | 是 | 接收结果的邮箱 |
| `report.enc_pubkey` | 否 | 预留：用来加密报告附件的服务商公钥 |
| `tasks` | 是 | 检测任务，1 到 32 项 |

**多语言文本**是一个从语言代码到字符串的对象，至少一项。客户端按“用户语言、`en`、任意一项”的顺序选取。每个字符串不超过 200 个字符。

**任务类型：**

| `kind` | 字段 | 默认值 | 功能点 |
| --- | --- | --- | --- |
| `dns` | `host` | | 基础连通 |
| `tcp` | `host`、`port`、`count`、`timeout_ms` | `count` 3，`timeout_ms` 5000 | 基础连通 |
| `tls` | `host`、`port`、`sni` | `port` 443 | 基础连通 |
| `ping` | `host`、`count` | `count` 10 | 基础连通 |
| `trace` | `host`、`max_hops` | `max_hops` 30 | 路由 |
| `http` | `url` | | 接口耗时 |
| `transfer` | `url`、`bytes` | | 持续传输，需要探测端点 |
| `keepalive` | `host`、`port`、`duration_s` | | 长连接保持，需要探测端点 |

上限：`count` 不超过 20，`timeout_ms` 在 500 到 30000 之间，`max_hops` 不超过 64，`duration_s` 不超过 600，`bytes` 不超过 50 MiB。

客户端遇到不认识的 `kind` 时，把该任务记为 `unsupported`，错误码 `task.unknown_kind`，其余任务照常执行。

## 7. 客户端的验证顺序

1. 规范化检测码，派生密钥。
2. 检查密文版本字节，解密。失败报 `code.decrypt_failed`。
3. 检查 `magic` 和 `flags`。不符报 `config.invalid`。
4. 用 `key_id` 在内置的可信公钥列表里找公钥。找不到报 `code.unknown_key`。
5. 验签。失败报 `code.bad_signature`。
6. 解析 JSON，检查 `v`、必填字段和各项上限。不符报 `config.invalid`。
7. 检查有效期。过期报 `code.expired`。尚未生效（`iat` 比当前时间晚 10 分钟以上）也报 `config.invalid`。
8. 对每个任务做目标策略检查，见第 8 节。

前 7 步任何一步失败，整份配置都不执行。

## 8. 目标策略

签发服务和客户端各检查一遍。客户端在域名解析之后，对解析出的每个地址再检查一遍。

禁止的目标：

- 环回、未指定、广播、组播地址
- 私网地址：`10.0.0.0/8`、`172.16.0.0/12`、`192.168.0.0/16`
- 链路本地：`169.254.0.0/16`、`fe80::/10`
- 运营商级 NAT 地址：`100.64.0.0/10`
- IPv6 唯一本地地址：`fc00::/7`
- 映射到上述 IPv4 地址的 IPv6 地址
- 主机名 `localhost`，以及以 `.local`、`.internal`、`.lan` 结尾的主机名

命中时该任务记为 `failed`，错误码 `policy.forbidden_target`，不发出任何探测包。

## 9. 可信公钥与轮换

- 客户端内置一个可信公钥列表。`key_id` 用来选公钥。
- 轮换时先发布内置了新公钥的客户端，再开始用新私钥签发。
- 测试向量使用公开的测试密钥。正式构建不得信任它。
