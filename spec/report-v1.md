# 报告规格 v1

状态：草案 · 2026-12-06

报告是一次检测的完整结果，JSON 格式。它与语言无关：只有数据和稳定的代码，没有给人看的句子。给人看的简要文字由客户端或服务商一侧的工具按语言渲染。

## 1. 结构

```json
{
  "v": 1,
  "config_id": "c_3f9a1c0e7b2d4a68",
  "preset_id": null,
  "issuer_id": "sp_demo",
  "started_at": 1796553600123,
  "finished_at": 1796553605456,
  "client": {
    "app": "npp-cli",
    "app_version": "0.1.0",
    "core_version": "0.1.0",
    "platform": "macos",
    "os_version": "26.1",
    "locale": "zh-Hans"
  },
  "environment": {
    "network_type": "wifi",
    "carrier": null,
    "proxy": "unknown",
    "proxy_signals": [],
    "public_ip": null
  },
  "results": [
    {
      "index": 0,
      "kind": "dns",
      "target": "game.example.com",
      "status": "ok",
      "started_at": 1796553600130,
      "duration_ms": 23,
      "data": { "addresses": ["203.0.113.10"] }
    },
    {
      "index": 1,
      "kind": "tcp",
      "target": "game.example.com:443",
      "status": "failed",
      "error": { "code": "tcp.timeout" },
      "started_at": 1796553600160,
      "duration_ms": 5003,
      "data": { "sent": 1, "succeeded": 0, "attempts": [{ "address": "203.0.113.10:443", "ok": false, "rtt_ms": null, "error": "tcp.timeout" }] }
    }
  ]
}
```

| 字段 | 说明 |
| --- | --- |
| `v` | 报告版本，固定为 1 |
| `config_id` | 检测码编号。免费基础检测时为 `null` |
| `preset_id` | 预置检测集的编号。付费检测时为 `null` |
| `issuer_id` | 服务商编号。免费基础检测时为 `null` |
| `started_at`、`finished_at` | Unix 毫秒 |
| `client` | 客户端信息。`platform` 取 `windows`、`macos`、`linux`、`android`、`ios`、`harmonyos` |
| `environment` | 网络环境，由客户端壳采集。采集不到的字段为 `null` 或 `unknown` |
| `results` | 每个任务一项，顺序与配置里的 `tasks` 一致 |

`environment.network_type` 取 `wifi`、`cellular`、`ethernet`、`other`、`unknown`。

`environment.proxy` 取 `none`、`system_proxy`、`vpn`、`unknown`。

| 取值 | 含义 | 对结果的影响 |
| --- | --- | --- |
| `vpn` | 流量在网络层被 VPN 或隧道类代理接管 | 各项结果量到的是经过它之后的连接，不是直连网络 |
| `system_proxy` | 系统设置了代理 | 探测直接连接、不走系统代理，结果是直连网络；用户的其他应用可能走代理 |
| `none` | 平台接口明确报告没有代理和 VPN | 无 |
| `unknown` | 没有识别到，也无法排除 | 无法判断 |

内核自己不会写出 `none`，因为它无法证明没有 VPN。

`environment.proxy_signals` 是字符串数组，说明 `proxy` 的依据。客户端必须忽略不认识的值。

| 信号 | 含义 |
| --- | --- |
| `placeholder_address` | 解析结果或连接地址落在 `198.18.0.0/15`。这个网段保留给基准测试，公网不路由，隧道类代理用它发放占位地址 |
| `system_proxy_setting` | 操作系统里配置了代理 |
| `proxy_env` | 进程环境变量里设置了代理 |

环境信息全部以只读方式取得。客户端不修改任何系统设置，见 `docs/architecture.md` 的原则 8。信号只记录“有没有”，不记录代理的地址和凭据。

## 2. 任务结果

| 字段 | 说明 |
| --- | --- |
| `index` | 任务在配置里的序号，从 0 开始 |
| `kind` | 任务类型，原样取自配置 |
| `target` | 目标的简短写法，用于显示 |
| `status` | `ok`、`failed`、`unsupported`、`skipped` |
| `error` | 状态不是 `ok` 时出现。`code` 是稳定的错误码，`detail` 是可选的技术细节，不翻译 |
| `started_at` | Unix 毫秒 |
| `duration_ms` | 耗时 |
| `data` | 该类型的详细数据，结构见第 4 节 |

四种状态的含义：

- `ok`：检测完成，没有发现问题。
- `failed`：检测完成，发现了问题，或者目标被策略禁止。
- `unsupported`：这个客户端做不了这项检测。原因在 `error.code` 里。
- `skipped`：因为用户取消或前置任务失败而没有执行。

## 3. 错误码

错误码一经发布不改含义。新增时只加不改。每个错误码在 `i18n/locales/*.json` 里有对应的 `error.<代码>` 文案。

| 错误码 | 含义 |
| --- | --- |
| `code.invalid_format` | 检测码或链接格式不对 |
| `code.decrypt_failed` | 解密失败，检测码与内容不匹配 |
| `code.unknown_key` | 签名用的公钥不在可信列表里 |
| `code.bad_signature` | 签名无效 |
| `code.expired` | 检测码已过期 |
| `code.not_found` | 平台上没有这个检测码 |
| `code.already_used` | 检测码已被另一台设备使用 |
| `code.platform_unavailable` | 连不上平台，无法取回配置 |
| `config.invalid` | 配置内容不合规格 |
| `policy.forbidden_target` | 目标地址被策略禁止 |
| `task.unknown_kind` | 客户端不认识这个任务类型 |
| `task.not_implemented` | 这个版本的客户端还没有实现这项检测 |
| `task.unsupported_platform` | 这个平台做不了这项检测 |
| `task.cancelled` | 用户取消 |
| `dns.no_records` | 域名解析没有返回地址 |
| `dns.failed` | 域名解析出错 |
| `tcp.timeout` | 连接超时 |
| `tcp.refused` | 连接被拒绝 |
| `tcp.unreachable` | 网络或主机不可达 |
| `tcp.failed` | 其他连接错误 |

## 4. 各类型的 `data`

**`dns`**

```json
{ "addresses": ["203.0.113.10", "2001:db8::10"] }
```

**`tcp`**

```json
{
  "sent": 3,
  "succeeded": 3,
  "rtt_min_ms": 41.2,
  "rtt_avg_ms": 44.0,
  "rtt_max_ms": 48.9,
  "attempts": [
    { "address": "203.0.113.10:443", "ok": true, "rtt_ms": 41.2, "error": null }
  ]
}
```

没有成功的连接时，三个 `rtt_*_ms` 字段为 `null`。

其余类型的 `data` 在实现时补充到本节。

## 5. 隐私

- 报告不包含设备标识、账号或位置。
- `environment.public_ip` 只有在用户同意的数据项里包含它时才填写。
- 发送前，客户端向用户展示将要发送的全部内容。

## 6. 防伪

v1 的报告没有签名，用户可以修改文件。有探测端点时，服务商可以用端点日志核对。给报告加设备侧证明的方案留到后续版本。
