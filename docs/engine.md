# AgentEngine 使用文档

本文档描述 `engine::AgentEngine`（sans-io agent 调度核心）的协议与使用约定。阅读对象：engine 的驱动方（driver，包括后续的 runtime 封装层）。

## 1. 定位与总览

AgentEngine 是**无 IO（sans-io）**的状态机：

- 它不持有任何外部资源：不发起模型调用、不执行工具、不管理并发。这些全部属于 driver。
- 它只维护协议状态：每个 agent 的执行状态（`agents`）、固定父子关系（`tree`）、嵌入调用拦截与订阅（`watch`）。
- 协议接口只有一条：`handle(Notice) -> Result<Vec<Ready>, Error>`。
  - `Ready` 是派给 driver 的**工作单**：driver 必须按序完成其中每一项（见 C1）。
  - `Error` 表示本次操作被拒绝，**引擎状态未变**（见 C3）。
- 引擎**从不排队、从不重发**：所有未完成的工作（待重发的请求、待执行的模型调用）只存在于 driver 侧。

一个典型的完整循环：

```
driver: handle(ModelFinish)           → 引擎 → Ready::CallAgent { call_id }
driver: 决定目标 agent
driver: handle(CallAgent { wait })    → 引擎 → Ready::CallModel { call_id, tool_specs }
driver: 执行模型
driver: handle(ModelFinish)           → 引擎 → Ready::NotifyAgent { watch_id, kind, ... }
driver: 把通知交付给 waiter，处理完成
driver: handle(NotifyAgentFinish)     → 引擎 → Ready::Standby { waiter }
```

## 2. 状态模型

### 2.1 单个 agent：cell 状态机

每个 agent 由一个 `AgentRun` 状态机驱动：

| 状态 | 含义 |
|---|---|
| `Standby` | 空闲，无操作在途 |
| `WaitModel` | 已授权一次模型调用（`CallModel` 已派发，等待 driver 执行模型） |
| `WaitTools` | 模型已返回工具调用，等待工具完成 |

转换只由 `handle` 触发：启动类 notice（`SpawnAgent` / `AttachAgent` / `CallAgent`）→ `WaitModel`；`ModelFinish` → `WaitTools` 或直接回到 `Standby`；`ToolFinish` / `NotifyAgentFinish` → 回到 `Standby`。

### 2.2 父子树（tree）

- `AttachAgent` 建立固定父子关系；`SpawnAgent` 创建无父根节点。
- `FreeAgent` 按**根优先**顺序释放整棵子树（`AgentsFreed.agents` 中根在前）。

### 2.3 订阅（watch）三层

| 层 | 内容 | 离开条件 |
|---|---|---|
| `calls` | 被拦截的 call-agent 工具调用，等待绑定 | 绑定为 watch，或所属 agent 被释放 |
| `active` | 已绑定、等待目标 run 结束的 watch | 目标 run 结束（移入 `notified` 并送达） |
| `notified` | 通知已送达、等待 driver ack 的 watch | `NotifyAgentFinish` 成功 |

## 3. Ready 义务表

| Ready | driver 义务 | 后续 Notice |
|---|---|---|
| `CallModel` | 按 `tool_specs` 发起一次模型调用，产出 `call_id` | `ModelFinish` |
| `CallTools` | 按序执行全部普通工具 | 每个工具一个 `ToolFinish` |
| `CallAgent` | 决定目标 agent：启动它、订阅它，或放弃 | `CallAgent` / `WatchAgent` / 忽略 |
| `Standby` | 仅获知该 agent 空闲 | 无 |
| `NotifyAgent` | 把完成通知交付给 waiter，处理完 ack | `NotifyAgentFinish` |
| `RetryLater` | 缓冲原请求，目标 `Standby` 后原样重发 | 原样重发原 notice |
| `AgentsFreed` | 释放 driver 侧对应资源 | 无 |

**批内顺序有保证**：`CallTools` 先于同批 `CallAgent`；`Standby` / `AgentsFreed` 先于随后同批的 `NotifyAgent`。driver 按序消费即可，无需重排。

## 4. Notice 前置与效果

| Notice | 前置条件 | 成功效果 | 失败 Error |
|---|---|---|---|
| `SpawnAgent` | 工具集无重复、无保留域 | 新根 agent，`CallModel` | `DuplicateToolSpec` / `ReservedToolDomain` |
| `AttachAgent` | parent 存在；`wait` 引用 parent 一个**仍被拦截**的 call-agent 调用 | 新子 agent 挂到 parent；该调用绑定为 watch；`CallModel` | `UnknownAgent` / `InvalidAgentWait` / `AgentCannotWatchSelf` / 工具集错误 |
| `CallAgent` | agent 存在；`wait`（若有）引用一个仍被拦截的调用 | 目标空闲：启动并绑定，`CallModel`；目标忙：`RetryLater`（无副作用） | `UnknownAgent` / `InvalidAgentWait` / `AgentCannotWatchSelf` / 工具集错误 / `AgentWaitCycle` |
| `WatchAgent` | 目标存在；`target_call_id` 等于其活跃模型调用；`wait` 合法 | 新 watch 绑定，无 Ready | `UnknownAgent` / `TargetNotRunning` / `InvalidAgentWait` / `AgentCannotWatchSelf` / `AgentWaitCycle` |
| `NotifyAgentFinish` | `watch_id` 是一个已送达的 watch | 移除订阅；Blocking 的还会完成 waiter 的工具调用（可能触发其 `Standby` 与级联通知） | `UnknownWatch` / 完成路径的 cell 错误 |
| `FreeAgent` | agent 存在 | 释放整棵子树：`AgentsFreed`；指向子树成员的 active watch 以 `Freed` 送达 | `UnknownAgent` |
| `ModelFinish` | agent 存在；`call_id` 是活跃调用；`tools` 全部已授权且 id 唯一 | 进入 `WaitTools`（`CallTools` + 拦截出的 `CallAgent`）或回到 `Standby`（并发 `NotifyAgent`） | `UnknownAgent` / `UnauthorizedToolSpec` / `UnacceptableAgentOperation` / `UnknownModelCall` / `DuplicateToolCall` |
| `ToolFinish` | agent 存在；`call_id` 当前 pending 且未被 Blocking 冻结 | 完成工具；run 全部完成则 `Standby`（并发 `NotifyAgent`） | `UnknownAgent` / `BlockingAgentCallHeld` / `UnacceptableAgentOperation` / `UnknownToolCall` / `UnexpectedCellReady` |
| `Cancel` | agent 存在 | 结束当前 run：`Standby`；该 run 上的 watch 以 `Cancelled` 送达（对空闲 agent 为空操作） | `UnknownAgent` |

注：`AgentWaitCycle` 只在 `WatchAgent` 与带 wait 的 `CallAgent` 路径可达——`AttachAgent` 的目标是全新 agent，结构性无环（见 C8）。

## 5. 使用约定

### C1 消费纪律（最重要）

**每次 `handle` 之前，上一轮返回的全部 `Ready` 必须已按序消费。**

- `Ready` 中的 token（`call_id` / `watch_id` / 工具调用 id）是后续 `Notice` 的凭据，丢失即无法完成对应操作；
- 引擎假设已派发的工作一定会回来（`ModelFinish` / `ToolFinish` / `NotifyAgentFinish`）。未消费的 `Ready` 会让对应 agent 永久停在中间状态，没有补救捷径。

### C2 凭据一次性

每个 token 至多回发一次对应的完成 notice。重复或未知 → `UnknownModelCall` / `UnknownToolCall` / `UnknownWatch` / `DuplicateToolCall`。`ToolFinish` 只能对**当前 pending** 的工具调用发送。

### C3 Error 原子性

`Err` 返回 = 操作被拒绝，**引擎状态未变**（所有校验先于状态变更）。driver 可以安全继续；被拒请求（包括其 `wait`）不会在引擎留下任何残留，后续处置完全由 driver 决定。

### C4 RetryLater 协议

- `RetryLater` 是中性信号：目标忙，既非成功也非错误。
- 引擎已**遗忘**该请求。driver 应缓冲原 notice，在收到目标的 `Standby` 后原样重发。
- 重发若遇 `InvalidAgentWait`：说明 `wait` 引用的工具调用已不在被拦截状态（已在他处完成或已释放）——丢弃该请求，并自行了结那个工具调用（例如 NonBlocking 的直接 `ToolFinish`）。

### C5 Blocking 冻结

`WaitMode::Blocking` 绑定后，waiter 的那个工具调用被引擎**冻结**：

- 引擎拒绝 `ToolFinish`（`BlockingAgentCallHeld`）；
- 唯一完成出口：处理送达的 `NotifyAgent` 后发 `NotifyAgentFinish`——引擎借此完成工具调用并解除冻结。

### C6 通知确认

每个 `NotifyAgent` 必须恰好 ack 一次（`NotifyAgentFinish`）：

- **NonBlocking**：ack 只移除订阅，无其他效果；工具调用本身仍由 driver 用 `ToolFinish` 完成（时机见 C7）。
- **Blocking**：ack 完成工具调用；若这是 waiter 本轮最后一个工具，waiter 回到 `Standby`，并可能级联产生新的 `NotifyAgent`。

### C7 NonBlocking 时序纪律

NonBlocking 绑定的工具调用，`ToolFinish` 必须发生在 **watch 绑定成功之后**（带 wait 的 `CallAgent` 返回 `CallModel`，或 `WatchAgent` 返回 `Ok`）。若在绑定前完成（例如请求还在缓冲中），之后的重发必得 `InvalidAgentWait`——引擎无法区分"未绑定"与"已失效"。

### C8 环拒绝

Blocking watch 拒绝成环（`AgentWaitCycle`）：A 阻塞等 B、B 阻塞等 A 会互相冻结、死锁。收到 `AgentWaitCycle` 后应改用 NonBlocking 或调整拓扑。**NonBlocking 边不参与环判定**（不冻结、不会成环）。

### C9 Free / Cancel

- `FreeAgent`：`AgentsFreed` 根优先；指向被释放成员的 **active** watch 立即以 `Freed` 送达；**已送达**的 `NotifyAgent` 不受影响、依然有效（不重发 Freed），按原样 ack。
- `Cancel`：只结束目标当前 run，其上的 watch 以 `Cancelled` 送达；Cancel 不触碰任何缓冲中的 `CallAgent` 请求（C4 依然适用）。

### C10 模型输出

`ModelFinish.tools` 必须与模型输出一致：id 唯一、`spec_id` 属于当前 `CallModel` 的授权集。违反 → `DuplicateToolCall` / `UnauthorizedToolSpec`（授权检查先于重复检查）。

## 6. 反例表

| 违约 | 后果 | 恢复 |
|---|---|---|
| 未消费上一轮 `Ready` 就再次 `handle` | 凭据丢失，agent 卡在中间状态 | 无捷径，只能按序消费后再继续 |
| 对冻结（Blocking）的工具调用发 `ToolFinish` | `BlockingAgentCallHeld` | 处理 `NotifyAgent` → `NotifyAgentFinish` |
| 对未知 / 已完成的调用发 `ToolFinish` | `UnknownToolCall` | 无（凭据已过期，丢弃） |
| 重复 ack 同一 `watch_id` | `UnknownWatch` | 无（一次性凭据） |
| `ModelFinish` 带未授权工具 | `UnauthorizedToolSpec` | 修正模型输出后重发 |
| `ModelFinish` 带重复工具 id | `DuplicateToolCall` | 修正模型输出后重发 |
| 目标忙时发带 wait 的 `CallAgent` | `RetryLater`（非错误） | 缓冲，目标 `Standby` 后重发 |
| Blocking 边成环 | `AgentWaitCycle`（绑定失败，状态未变） | 改 NonBlocking 或调整拓扑 |
| `WatchAgent` 对已结束的 run | `TargetNotRunning` | 用新 run 的 `call_id` 重发，或等 `Standby` 后改用 `CallAgent` |
| 在 NB 绑定前完成其工具调用 | 后续重发 `InvalidAgentWait` | 丢弃旧请求，重新发起调用 |
