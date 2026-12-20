# 自动化开发流程

版本 0.3.1 · 2026-12-20 · 状态：已合并并启用，正在第一次实跑（进展见第 11 节）

本文说明 NetPathProof 从一条 Issue 到一次发布的自动化流程：哪些步骤由 Agent 完成，哪些步骤必须由人批准，以及这些限制是靠什么保证的。

## 1. 一句话

**Agent 负责干活，人只在四个闸门上做决定，闸门由 GitHub 自身的机制强制执行，而不是靠提示词约束 Agent。**

开发和验证由 Grok Build（xAI 的开源命令行编程 Agent，`grok` 命令的无头模式）在 GitHub Actions 里完成。Claude Code 用于你在本机的交互式开发，以及维护流水线本身。两边共用同一份项目约定（`AGENTS.md`）、同一个质量门禁脚本（`verify.sh`）和同一个 Stop 门禁（`stop-gate.sh`）。

## 2. 为什么是 Grok Build，不是 Grok Bot

xAI 有三个听起来相近的产品，能力和可控性差别很大。结论来自官方文档（docs.grok.com）和 Grok Build 的源码（github.com/xai-org/grok-build，Apache-2.0）。

| | Grok Build 命令行 | Grok Build 云端 Agent + Bugbot | Grok Bot |
| --- | --- | --- | --- |
| 是什么 | 终端里的编程 Agent，可无头运行 | 云端虚拟机里的编程 Agent；Bugbot 自动评审 PR | 通用的「AI 队友」，有一台云端电脑 |
| 怎么触发 | 我们自己的工作流调用 | 在 Issue 或 PR 里 @ 它、Slack、API | 应用、Slack、定时或事件触发的例行任务 |
| 「先批准计划再开发」 | 我们用 GitHub 标签和环境实现 | 文档里没有 | 文档里没有 |
| 需要给它的权限 | 一把 API 密钥；对仓库**只读** | 安装 GitHub App，权限包括代码、PR、Actions 和仓库管理 | 连接你的 GitHub 账号 |
| 行为是否可审计 | 源码公开，每个参数可查 | 黑盒 | 黑盒 |
| 计费 | API 按量 | Premium 以上订阅，按量 | 订阅 |

选 Grok Build 命令行的理由只有一个：**只有它能放进「Agent 没有写权限、闸门由 GitHub 强制」这个结构里。** 另外两个都要求把仓库的写权限交给 Agent 本身，闸门就只能靠它自觉。

Bugbot 可以以后作为闸门 3 之前的第三方意见加进来（它会在 PR 上发一个检查），但它的检查默认是「中性」结论，不能当必需检查用，所以目前没有接入。

## 3. 流程

```mermaid
flowchart TD
    I["Issue"] -->|"你加标签 agent:spec"| S["① 规格 Agent<br/>只读工具，把 Issue 写成需求规格"]
    S --> G1{{"闸门 1 · 需求<br/>你加标签 spec:approved"}}
    G1 -->|"要修改：直接编辑评论，<br/>或留言后重新加 agent:spec"| S
    G1 --> P["② 计划 Agent<br/>先写验收测试 + 实施计划<br/>开草稿 PR"]
    P --> G2{{"闸门 2 · PR<br/>你给 PR 加标签 plan:approved"}}
    G2 --> D["③ 开发 Agent<br/>按计划实现<br/>Stop 门禁：检查不过不许收工"]
    D --> V["④ 验证 Agent（全新上下文）<br/>+ 工作流自己跑的项目检查<br/>+ 三平台 CI"]
    V -->|"不通过：报告退回开发 Agent<br/>最多 3 轮，之后转人工"| D
    V --> G3{{"闸门 3 · 合并<br/>你审查、批准、合并"}}
    G3 -->|"要修改：写评审意见，<br/>加标签 agent:revise"| D
    G3 --> B["⑤ 自动出包<br/>命令行三平台 + 桌面客户端"]
    B --> G4{{"闸门 4 · 发布<br/>你在 Actions 里批准 release 环境"}}
    G4 --> R["GitHub Release<br/>安装包 + 校验和 + 构建来源证明"]
```

## 4. 四个闸门

| 闸门 | 你批准的是什么 | 怎么批准 | 靠什么强制 |
| --- | --- | --- | --- |
| 1 需求 | 规格 Agent 写的需求规格和验收标准 | Issue 加标签 `spec:approved` | 工作流检查加标签的人有写权限且不是机器人；机器人加的标签不会触发后续流程 |
| 2 PR | 实施计划和验收测试（草稿 PR） | PR 加标签 `plan:approved` | 同上；计划阶段只允许新增测试文件，其他改动会被拒绝 |
| 3 合并 | 代码、验证报告、CI 结果 | 在 PR 上 Approve 并合并 | 分支保护：必须有代码所有者批准，必须通过三平台 CI 和 `agent-verify` |
| 4 发布 | 把这个版本公开发布 | 在 Actions 页面批准 `release` 环境 | GitHub 环境的必需审批人；环境没配审批人时工作流拒绝发布 |

没有任何一个 Agent 能自己通过闸门：Agent 运行的那台机器没有写权限，改不了标签、提交不了代码、合并不了 PR。

四个闸门还有第二种批准方式：在 Issue 下评论一条带一次性验证码的指令。这是为了不登录 GitHub 时能从 Grok Bot 里处理，见第 13 节。

## 5. 日常怎么用

1. 提 Issue（用模板），加标签 `agent:spec`。
2. 几分钟后 Issue 下出现需求规格。读一遍，重点看验收标准和「产品承诺」一节。满意就加 `spec:approved`；不满意就直接改那条评论，或者留言说明后再加一次 `agent:spec`。
3. 草稿 PR 出现，描述里是实施计划，第一个提交是验收测试。这是决定「做成什么样」的最后机会，改计划比改代码便宜。满意就给 PR 加 `plan:approved`。
4. 等。开发、CI、独立验证自动进行，验证不通过会自动退回重做。全部通过后 PR 转为「可评审」，带一份验证报告。
5. 像评审同事的代码一样评审它。要改就写评审意见并加 `agent:revise`；没问题就批准并合并。
6. 合并后自动打包。如果这次合并改了版本号，Actions 里会出现一个等你批准的发布任务。

每条 Agent 评论的末尾有这次运行的轮数和费用，异常结束（撞到轮数上限、认证失败等）也写在那里。卡住时 PR 会带上 `needs-human` 标签，并在评论里说明原因。

## 6. 用到的 Grok Build 能力

这一版（0.2）的改动都在这里：把自己搭的东西换成 Grok Build 原生就有的。每一项都在源码或随源码发布的用户手册里核对过。

| 能力 | 用在哪 | 换来什么 |
| --- | --- | --- |
| **Stop hook**（兼容 Claude Code 的格式和配置文件） | 开发 Agent。用的就是 `.claude/settings.json` 里那一个 hook；流水线里由 `run-agent.sh` 把它装成 CI 机器自己的 hook（原因见第 11 节） | 开发 Agent 想收工时，`stop-gate.sh` 跑检查，不通过就把输出退给它继续修，最多 6 次。以前要等它收工、提交、跑完 CI 和验证 Agent 才发现测试没过，白跑一整轮 |
| **工具白名单** `--tools` | 规格 Agent 只有读文件、搜索、列目录三个工具 | 读公开 Issue 文字的那个 Agent 没有 shell、不能写文件、不能上网。被诱导了也无事可做 |
| **子进程环境变量策略** `shell_environment_policy` | 流水线里所有 Agent | Agent 运行的命令（包括它刚写的代码）看不到 API 密钥。这是上一版留下的主要风险 |
| **结构化输出** `--json-schema` | 验证 Agent 的结论 | 结论的格式由 Grok Build 校验，不再依赖 Agent 自己把 JSON 文件写对 |
| **JSON 结果** `--output-format json` | 所有 Agent | 每次运行的轮数、费用、结束原因可见；规格直接取自最终回答 |
| **拒绝规则即时生效** `.grok/config.toml` | 开发 Agent | 碰受保护路径时当场被拒，而不是干完之后整份产出被拒 |
| **项目信任** `--trust` | 所有 Agent | 无头模式下不显式信任，项目规则和 hook 根本不会加载。上一版漏了这一点 |
| `--prompt-file`、`--disable-web-search`、`GROK_MEMORY=0` | 所有 Agent | 提示词不受命令行长度限制；不上网；两次运行之间不留记忆 |

没有用的：会话续接（`--resume`）可以让返工轮次接着上一轮的上下文，省钱，但要跨作业保存会话文件，等实跑后看返工成本再决定。

## 7. 组成

| 文件 | 作用 |
| --- | --- |
| `AGENTS.md` | 所有 Agent 共用的项目约定：三条产品承诺、命令、容易出错的约定 |
| `CLAUDE.md` | 引入 `AGENTS.md`，加几条只对 Claude Code 有意义的说明 |
| `scripts/automation/verify.sh` | 唯一的质量门禁。Stop 门禁、CI 里的 Agent、人，跑的都是它 |
| `scripts/automation/stop-gate.sh` | Stop 门禁。Claude Code 和 Grok Build 共用一个脚本 |
| `scripts/automation/prompts/` | 四个角色的提示词，和验证结论的 JSON Schema |
| `scripts/automation/run-agent.sh` | 唯一知道怎么启动 Grok Build 的地方。换 Agent 或调参数只改这一个文件 |
| `scripts/automation/grok/ci-config.toml` | CI 机器上 Grok Build 的用户级配置：不让子进程继承密钥 |
| `scripts/automation/guard-paths.sh` | 提交前检查 Agent 改了哪些文件，越界就拒绝 |
| `scripts/automation/collect-context.sh` `publish-*.sh` | 每个阶段前收集输入、阶段后发布结果 |
| `scripts/automation/bootstrap-github.sh` | 一次性的仓库设置：标签、环境、分支保护 |
| `scripts/automation/command.sh` `totp.mjs` | 评论指令的处理和一次性验证码的校验（第 13 节） |
| `scripts/automation/setup-chat-approval.sh` | 一次性的设置：验证码密钥、`chat-approval` 环境、只认验证码的模式 |
| `scripts/automation/grok-bot/` | 给 Grok Bot 用的技能说明和查看脚本 |
| `.github/workflows/_agent-run.yml` | 运行一个 Agent 的通用作业 |
| `.github/workflows/agent-{spec,plan,dev,verify}.yml` | 四个阶段 |
| `.github/workflows/agent-command.yml` | 评论指令的入口 |
| `.github/workflows/release.yml` | 打包与发布 |
| `.claude/settings.json` | 权限规则和 Stop hook（Claude Code 和 Grok Build 都读）、Claude Code 的沙盒 |
| `.claude/agents/verifier.md` | 本机用的独立验证子 Agent，评分标准与 CI 里的验证 Agent 相同 |
| `.grok/config.toml` | 只对 Grok Build 生效的规则：流水线自身的文件不许改 |

## 8. 安全模型

这是一个公开仓库，任何人都能提 Issue，而 Issue 的文字会被 Agent 读到。所以设计上假定 Agent 可能被诱导去做不该做的事，并让它即使被诱导也做不成。

**每个阶段拆成三个作业，权限不重叠。**

| 作业 | 做什么 | 有什么 | 没有什么 |
| --- | --- | --- | --- |
| prepare | 核对触发人权限，从 GitHub 取出本阶段的输入，存成文件 | 只读令牌 | Agent 密钥 |
| agent | 运行 Agent | Agent 密钥、只读令牌 | 任何写权限 |
| publish | 在一台全新的机器上检查 Agent 的产出，再提交、评论、改标签 | 写令牌 | Agent 密钥；不执行 Agent 写的任何代码 |

Agent 的产出只以两种形式离开它的机器：一个补丁文件，和 `.agent-out/` 里的几个文本文件。publish 作业把补丁应用到一份干净的检出上，所以 Agent 在自己机器上对 `.git` 做的任何手脚（钩子、配置）都带不过来。

**每个角色只拿到它需要的。**

| 角色 | 工具 | 沙盒 | 读到的输入 |
| --- | --- | --- | --- |
| 规格 | 读文件、搜索、列目录 | `strict`：只读仓库，子进程不能联网 | Issue 原文（不可信） |
| 计划 | 全部（不含上网） | `workspace`：只能写仓库目录和 `/tmp` | 批准过的规格；Issue 原文作参考 |
| 开发 | 全部（不含上网） | `workspace` | 批准过的规格和计划；有写权限的人写的评论 |
| 验证 | 全部（不含上网） | `workspace`，改动事后丢弃 | 批准过的规格和计划；项目检查的日志 |

所有角色都不能 `git push`、不能用 `gh`、不能 `sudo`，这些是拒绝规则，在任何权限模式下都生效。

**密钥不进子进程。** Grok Build 进程本身需要 API 密钥，但它启动的命令不继承：`ci-config.toml` 里的环境变量策略会在命令启动前去掉所有名字里带 KEY、SECRET、TOKEN 的变量。这份配置装在 CI 机器的用户目录下，沙盒让它对 Agent 只读。Stop 门禁是由 Grok Build 直接启动的，不经过这个策略，所以 `stop-gate.sh` 自己在跑检查之前做同样的清理。

**流水线自身不可被 Agent 修改。** `.github/`、`.claude/`、`.grok/`、`scripts/automation/`、`AGENTS.md`、`CLAUDE.md` 是受保护路径。Grok Build 的拒绝规则让 Agent 当场改不了，`guard-paths.sh` 在提交前再查一遍，补丁里只要碰到就整体拒绝。工作流用 `pull_request_target` 触发，脚本一律取自默认分支，Agent 分支上的同名文件不会被执行。

**验证结论不由 Agent 一个人说了算。** 通过需要两个条件同时成立：工作流自己运行的 `verify.sh --all` 通过，并且验证 Agent 给出 `pass`。Agent 不能把失败的检查说成通过，检查通过也不等于验证通过。

**仍然存在的风险，需要你知道：**

- 环境变量策略和沙盒都是 Grok Build 的功能，没有在 CI 上实测过。在确认它们生效之前，仍然建议使用专门为本仓库创建、设置了消费上限的密钥。
- 流水线里 Agent 加载的项目规则来自它工作的那个分支，Stop hook 调用的 `stop-gate.sh` 也是。Agent 自己改不了这些文件，但任何有写权限的人推到 `agent/issue-*` 分支上的改动会被加载。这个仓库只有你一个人有写权限。
- 来自 fork 的 PR 不会被 Agent 验证（同样是因为密钥）。要验证外部贡献，先把分支推到本仓库。
- `enforce_admins` 是关闭的：你作为管理员可以绕过分支保护。这是有意的，因为单人仓库里你无法批准自己的 PR。闸门 3 对 Agent 的 PR 是强制的，对你自己的 PR 靠自觉。

## 9. Claude Code 一侧

你提供的那份「最新编程方法」里的做法，逐条核对了 Anthropic 的官方文档和更新日志，在本项目里的落地情况如下。

| 做法 | 核对结果 | 本项目的落地 |
| --- | --- | --- |
| 精简 `CLAUDE.md`，不堆砌全大写强调 | 属实。官方页面标题是「Best practices for Claude Code」，不是「Rethinking…」。官方建议每个文件 200 行以内 | `AGENTS.md` 约 65 行，只写从代码里看不出来的东西，没有全大写指令。`CLAUDE.md` 用 `@AGENTS.md` 引入 |
| `/doctor prompt-audit` | 命令存在。它标出的是为旧模型写的指令、失效的文件引用、互相矛盾的指令，不是泛指「冗余规则」 | 以后改 `AGENTS.md` 之后跑一次 |
| Auto 模式作为默认权限模式 | 属实，`permissions.defaultMode` 的取值是 `auto`。但写在项目设置里会被忽略，只能写在你的用户设置里，或启动时指定 | 没有写进项目设置。需要的话在你自己的 `~/.claude/settings.json` 里开 |
| `deny` 规则和沙盒 | 属实 | `.claude/settings.json`：禁止强推、直接推 `main`、合并 PR、发布、读取密钥和证书文件；推送和开 PR 需要确认；开启沙盒并放行 cargo 与 pnpm 的缓存目录和仓库源 |
| 先写验收测试 | 官方最佳实践 | 流程里的独立阶段：计划 Agent 只能写测试，测试经你批准后才开始开发；开发阶段改动已有测试会在 PR 里标出 |
| Stop hook | 属实 | `stop-gate.sh`：结束一轮对话时，对改动过的部分跑 `verify.sh`，不通过就让 Agent 继续修。没有相关改动时不运行，同一状态通过过就不重复跑，连续三次不过就放行并提示。Grok Build 用的是同一个 hook |
| 全新上下文的独立评审 | 属实。`/code-review --stack` 见于 2.1.352 的更新日志 | CI 里是单独的验证 Agent；本机是 `verifier` 子 Agent |
| Claude Platform 插件、`claude --cloud` | 均属实（前者见更新日志，后者见命令行参考） | 与本流程无关，未使用 |

如果你也想在本机用 Grok Build：在仓库里运行一次 `grok --trust`，它就会加载同一份规则和同一个 Stop 门禁。xAI 还有一个官方的 Claude Code 插件（`xai-org/grok-build-plugin-cc`），可以让 Claude Code 把评审交给 Grok Build，适合做本机的跨模型复核。本项目没有安装它。

## 10. 启用步骤

按顺序做，前一步没完成后一步不会生效。

1. **合并本次改动到 `main`。** `issues` 和 `pull_request_target` 触发的工作流只认默认分支上的版本。
2. **运行仓库设置脚本。** 先看它打算做什么，再执行：

   ```bash
   scripts/automation/bootstrap-github.sh
   ```

   ```bash
   scripts/automation/bootstrap-github.sh --apply
   ```

3. **添加 Agent 密钥。** 在 xAI 控制台为本仓库单独创建一把密钥并设置消费上限，然后：

   ```bash
   gh secret set XAI_API_KEY
   ```

4. **（可选）设置仓库变量。**

   | 变量 | 作用 |
   | --- | --- |
   | `GROK_VERSION` | 固定 Grok Build 的版本。建议第一次跑通后就固定 |
   | `GROK_MODEL` | 计划和开发用的模型。可用的名字用 `grok models` 查 |
   | `GROK_SPEC_MODEL` | 规格用的模型，可以选便宜的 |
   | `GROK_VERIFY_MODEL` | 验证用的模型。和开发用不同的模型，独立性更好 |
   | `GROK_EFFORT` | 推理强度 |
   | `MAX_DEV_ROUNDS` | 开发轮数上限，含首轮（默认 3） |
   | `AGENT_SANDBOX` | 覆盖沙盒档位，只用于排查沙盒启动失败 |

5. **用一条小 Issue 试跑一遍。** 建议选一个只动文案或只加一条测试的改动。先看 agent 作业里「Run the agent」一步开头的日志，确认 `AGENTS.md`、项目规则和 Stop hook 被加载了。

## 11. 已验证和未验证

### 第一次实跑（2026-12-20）

合并进 `main` 并运行 `bootstrap-github.sh --apply` 之后，在 GitHub 上实际确认的：

- 所有工作流被 GitHub 正常解析。`main` 上的 CI 通过；发布工作流的五个打包作业全部成功（三个平台的命令行、macOS 和 Windows 的桌面包），版本没变所以没有发布。
- 仓库设置生效：十个标签、两个需要审批的环境、`main` 的分支保护，都从 GitHub 读回来核对过。
- 给 Issue 加 `agent:spec` 标签能触发规格阶段，收集、Agent、发布三个作业依次运行。Agent 失败时，Issue 下收到失败说明，标签被撤掉。
- Grok Build（1.0.116）在 Ubuntu 机器上能安装，加载了 `AGENTS.md`、`CLAUDE.md`、54 条权限规则和 `verifier` 子 Agent。
- `strict` 沙盒在 Ubuntu 机器上确实生效：它拦住了对工作目录之外文件的读取。

实跑发现并已修掉的两个问题：

- **规格 Agent 读不到提示词。** 沙盒从 `grok` 进程启动时就生效，`strict` 只允许读工作目录和 `~/.grok`，而提示词文件在可信检出里。现在由 `run-agent.sh` 读出提示词，作为文本传给 `grok`。
- **项目里的 Stop hook 没有被加载。** Grok Build 靠 git 根目录找项目 hook，而它打不开 SHA-256 格式的仓库（本仓库就是），报 `unknown object format 'sha256'`。权限规则和 `AGENTS.md` 不受影响。现在由 `run-agent.sh` 把同一条 hook 从可信检出装到 `~/.grok/hooks/` 下，作为 CI 机器自己的 hook。在本机用 Grok Build 时仍有这个问题，需要自己把这条 hook 放进 `~/.grok/hooks/`。

这两处修复还没有在 GitHub 上跑过。规格阶段之后的各阶段（计划、开发、验证、评论指令、发布审批）也都还没有实跑。

在本机验证过的：

- `verify.sh --all` 在当前代码上通过，九项检查与 CI 一致。
- Stop 门禁，用 Claude Code 和 Grok Build 两种事件格式都测过：没有相关改动时静默放行；故意破坏格式后拦截并给出原因；连续失败后放行并提示；修好后通过，再次运行走缓存；会话关闭时的那次触发被忽略；流水线里只对开发角色生效；它运行的检查看不到名字里带 KEY、SECRET、TOKEN 的环境变量。
- `run-agent.sh`，用一个假 Agent 测过：各角色得到的命令行参数；规格取自最终回答；验证结论取自结构化输出，并优先于 Agent 自己写的文件；撞到轮数上限、认证失败、崩溃三种情况都被正确归类并写进评论。
- 路径守卫和补丁交接，四种情况：计划阶段只加测试（放行）、计划阶段改源码（拒绝）、开发阶段正常改动（放行并标出依赖和测试变更）、开发阶段改流水线并植入 git 钩子（拒绝，钩子没有被带到干净的检出里）。
- 各阶段的收集与发布脚本，用一个假的 `gh` 跑过：陌生人伪造的规格评论和留言不会进入任何 Agent 的输入；验证结论的五种组合（检查失败、Agent 判失败、判决文件缺失或不是 JSON、结果过期）都不会被记成通过；没有写权限的人和机器人加的标签被拒绝。
- 发布判定：版本没变不发布；手动触发但环境没有审批人时拒绝发布。
- 发布工作流里的桌面构建命令在 macOS 上能产出 `NetPathProof.app`（只打了 app 包，没有打 dmg）。
- 所有工作流、模板、配置文件语法正确。仓库设置脚本的演练模式输出正确。
- 评论指令，用假的 `gh` 跑了三十多种情况：验证码算法对上了标准（RFC 6238）的测试向量；陌生人和机器人账号的指令不被理会；错的验证码、过期的验证码、用过的验证码、用错档位的验证码都被拒绝；连续五次错码后暂停一小时；合并前逐项核对验证状态和 CI；合并和批准发布用的是所有者令牌，其余操作用的是工作流令牌；没有配置密钥时全部拒绝。
- 给 Grok Bot 的查看脚本，用假的 `curl` 测过四个命令的输出。

从 Grok Build 源码和手册确认、但没有实际运行过的（本机没有安装 Grok Build，也没有密钥）：

- 无头模式的参数、JSON 输出的字段名、退出码（0 成功，1 出错，130 和 143 是被信号终止）。
- Stop hook 的阻塞约定（退出码 2，stderr 作为反馈；每轮最多 8 次）、它读取 `.claude/settings.json`、它设置 `CLAUDE_PROJECT_DIR`。
- `--trust`、`--tools`、`--json-schema`、拒绝规则的匹配方式、各沙盒档位的读写范围。

有一点要注意：GitHub 上的源码快照是 2026 年 9 月的，CI 装的是当前的稳定版，行为可能有出入。第一次跑通后请用 `GROK_VERSION` 固定版本。

没有验证的，第一次实跑时要留意：

- **`workspace` 沙盒能否在 GitHub 的 Ubuntu 机器上正常工作。** `strict` 已经确认生效，计划、开发、验证三个阶段用的 `workspace` 还没有跑到。它在 Linux 上用 Landlock 和 bubblewrap，而 Ubuntu 24.04 默认限制 bubblewrap 需要的内核功能，工作流里已经加了安装和放开限制的两行。启动失败的话，先用 `AGENT_SANDBOX` 变量定位问题。
- **沙盒里的 cargo 和 pnpm。** `workspace` 沙盒只允许写仓库目录和 `/tmp`，所以工作流把两者的缓存目录都挪到了 `/tmp` 下。没有实测。
- **环境变量策略是否如文档所述。** 即子进程确实拿不到密钥。可以在试跑的 Issue 里让开发 Agent 运行 `env`，看输出里有没有 `XAI_API_KEY`。
- **手动触发的 CI 能否满足分支保护的必需检查。** Agent 的提交是用工作流令牌推送的，不会自动触发 CI，所以由 `publish-dev.sh` 显式触发。按 GitHub 的规则，检查结果挂在提交上，应该能被分支保护认到，但没有实测。如果认不到，改用一个 GitHub App 的令牌推送。
- **评论指令在 GitHub 上的实际运行。** 尤其是三点：工作流令牌能否触发其他工作流的手动运行；`chat-approval` 环境的密钥能否被评论触发的作业读到；所有者令牌的三项权限是否正好够合并和批准发布。
- **Grok Bot 一侧完全没有实测。** 技能文件的格式、它的电脑上有没有 `jq`、密钥能否稳定地进到环境变量里，都只来自文档和论坛。
- **Windows 桌面包能否正常安装和运行。** 发布工作流已经能构建出安装包，但没有人装过。这一项仍标为实验性，失败不阻塞发布。
- **`.claude/settings.json` 里的 Claude Code 沙盒配置。** 放行的目录和域名是按 cargo 和 pnpm 的需要写的，没有在开启沙盒的会话里实测。遇到被沙盒拦住的命令，Claude 会请求你批准在沙盒外重试。

## 12. 「上架」目前指什么

现在的发布是 GitHub Release：三个平台的命令行、macOS 和 Windows 的桌面安装包、校验和、构建来源证明。安装包**没有签名**，首次打开时系统会警告。

应用商店上架没有接入，因为缺少只有你能提供的东西：

| 目标 | 需要 |
| --- | --- |
| macOS 签名与公证 | Apple Developer 账号、Developer ID 证书、公证用的 API 密钥 |
| Windows 签名 | 代码签名证书（或 Azure Trusted Signing） |
| App Store / TestFlight | Apple Developer 账号、App Store Connect API 密钥、描述文件；项目尚未生成 iOS 工程 |
| Google Play | Play Console 账号、上传密钥、服务账号；项目尚未生成 Android 工程 |
| Microsoft Store | 合作伙伴中心账号 |

`store` 环境已经预留（同样需要你批准）。等某个渠道的账号和证书就绪后，在 `release.yml` 里加一个使用该环境的作业即可，流程的其余部分不用动。

## 13. 不上 GitHub 时：从 Grok Bot 查看和审批

Grok Bot 在这里只当遥控器：它替你看有什么在等、把内容念给你、把你的决定发成一条评论。它不参与开发，也不替你做决定。

### 13.1 为什么审批要验证码

Grok Bot 用你的 GitHub 身份发评论，GitHub 分不清那是你还是它。而它会读公开 Issue 里陌生人写的字，有可能被一段话骗去发一条「批准」。所以评论里的批准必须带一个它造不出来的东西：你手机验证器应用里的 6 位一次性验证码。

- 验证码分两档，互不通用。**dev** 用于批准规格和计划，**release** 用于合并和发布。你为批准一份规格报出的码，不能被拿去发布。
- 每个码只能用一次，两分钟内有效。连续五次错码后，评论审批暂停一小时。
- 不带批准性质的指令（写规格、退回修改、重新验证）不需要验证码。它们最多花掉一次 Agent 运行的费用。
- 启用后，`spec:approved` 和 `plan:approved` 两个标签不再起批准作用（仓库变量 `APPROVAL_MODE=code`）。否则一把能给 Issue 贴标签的令牌就能绕过验证码。在 GitHub 网页和手机应用上，也改用评论指令批准这两步。合并和发布仍然可以照旧在 GitHub 上批准。

### 13.2 指令

指令写在评论的第一行，单独一行。除了发布，都可以写在对应的 Issue 下面。

| 指令 | 作用 | 验证码 |
| --- | --- | --- |
| `/npp spec` | 写（或重写）规格 | 不需要 |
| `/npp approve spec <码>` | 闸门 1：批准规格 | dev |
| `/npp approve plan <码>` | 闸门 2：批准计划和验收测试 | dev |
| `/npp revise` | 退回给开发 Agent，第二行起是你的意见 | 不需要 |
| `/npp verify` | 重新做独立验证 | 不需要 |
| `/npp approve merge <码>` | 闸门 3：批准并合并 | release |
| `/npp approve release <版本> <码>` | 闸门 4：批准等待中的发布，例如 `v0.2.0` | release |

流水线会回一条评论：以 ✅ 开头表示已接受，否则是拒绝的原因。

### 13.3 两把令牌

| | 给谁 | 权限（都只限这一个仓库的细粒度令牌） | 说明 |
| --- | --- | --- | --- |
| 评论令牌 | Grok Bot | Issues：读写 | 只能发评论和开 Issue。读取不需要令牌，因为仓库是公开的 |
| 所有者令牌 `NPP_OWNER_TOKEN` | 存在 GitHub 的 `chat-approval` 环境里，Grok Bot 拿不到 | Contents、Pull requests、Deployments：读写 | 可选。只有它在，才能用评论合并和批准发布 |

所有者令牌能向仓库推送代码，是这套东西里权限最大的一样。它只在验证码通过之后、由 `main` 分支上的工作流使用。如果你不想让这样一把令牌存在，就不要创建它：合并和发布继续在 GitHub（网页或手机应用）上做，前两个闸门照样能从 Grok Bot 处理。

### 13.4 启用

1. 先完成第 10 节的启用步骤。
2. 在你自己的终端里运行下面的命令。它会创建环境、生成两个验证码密钥并各显示一次，请当场加进验证器应用（Google Authenticator、1Password 等都可以）。

   ```bash
   scripts/automation/setup-chat-approval.sh --apply
   ```

3. 在 GitHub 的 Settings → Developer settings → Fine-grained tokens 里创建评论令牌，按 13.3 的表设置权限。
4. 可选：创建所有者令牌并存入环境。

   ```bash
   gh secret set NPP_OWNER_TOKEN --env chat-approval
   ```

5. 在 Grok Bot 里：
   - 把 `scripts/automation/grok-bot/SKILL.md` 加进技能库。
   - 通过它的密钥卡片提供两个环境变量：`NPP_REPO`（`ucgui2015/NetPathProof`）和 `NPP_GITHUB_TOKEN`（评论令牌）。
   - 加一条 Ask first 规则：「向 GitHub 发评论或创建 Issue 之前先问我」。
   - 不要给它连接带写权限的 GitHub 连接器。它需要的读写都走 `npp-remote.sh`。

之后在 Grok Bot 里说「有什么在等我」「给我看 12 号」「批准 12 号的规格，验证码 123456」即可。

### 13.5 剩下的风险

- **同一档内的调包。** 你报出一个 dev 码想批准 12 号的规格，被骗的 Grok Bot 可以拿它去批准 13 号的计划。后果是多跑一次 Agent，产出仍然过不了合并闸门。release 档同理：合并和发布之间可以调包，所以报 release 码之前先看一眼 `pending` 里有没有别的东西在等。
- **Grok Bot 念给你的内容可能不准。** 它的摘要不是原文。合并和发布这两步，建议至少看一眼它给的文件清单和验证结论。
- **验证码出现在公开评论里。** 它在两分钟后失效，且只能用一次，但请不要在同一个验证器条目上复用别处的密钥。

### 13.6 Grok Bot 目前的限制

以下来自 2026 年 12 月的官方文档和论坛，没有实测：

- 它自带的 GitHub 连接器创建 Issue 和 PR 的功能当时是坏的，所以本方案不依赖连接器，而是让它在自己的电脑上运行 `npp-remote.sh`。
- 它没有固定的「指令」设置页，长期规则靠技能；记忆只保留最近几千个字符，不适合放规则。
- 它的 Ask first 规则「不是硬性拦截」。这正是验证码存在的原因。
- 例行任务可以按时间或 GitHub 事件触发并在聊天里通知你，但「Issue 新建」不在事件列表里。需要提醒的话，可以建一个每天运行 `npp-remote.sh pending` 的例行任务；例行任务里不要让它发任何评论。
