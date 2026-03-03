# QQ 农场助手 (Rust)

QQ 农场自动化工具，使用 Rust 重写，单二进制部署，内置 Web 管理面板。

## 功能

### 农场自动化
- 自动浇水、除草、杀虫
- 自动收获成熟作物
- 自动清除枯萎作物并重新种植
- 智能选种策略（最高经验/最高利润/指定作物等）
- 自动施肥（普通/有机肥料）
- 土地推送即时响应（服务端推送土地变化时立即处理）
- 自动出售收获的果实

### 好友互动
- 自动巡视好友农场
- 帮好友浇水、除草、杀虫
- 自动偷取成熟作物
- 可选恶作剧（放虫、放草）
- 好友黑名单管理
- 操作次数限制与每日重置

### 日常任务
- 自动领取邮件奖励
- 自动领取分享奖励
- 自动领取月卡奖励
- 自动领取 QQ 会员礼包
- 自动领取开服红包
- 自动领取商城免费礼包
- 自动完成并领取每日/成长任务

### 管理面板
- 多账号管理（添加/删除/启停）
- 实时状态监控（等级、金币、经验、在线时长）
- 实时日志流（WebSocket 推送）
- 农场可视化（土地状态、作物阶段、成熟倒计时）
- 好友列表查看与黑名单设置
- 背包物品查看
- 自动化开关与参数配置
- 种子效率排行榜
- 二维码扫码登录

## 技术栈

- **语言**: Rust
- **异步运行时**: Tokio
- **网络协议**: WebSocket + Protobuf（与游戏服务器通信）
- **Web 框架**: Axum
- **模板引擎**: Askama
- **前端**: HTML + vanilla JS + WebSocket（无框架依赖）

## 项目结构

```
qq-farm-rust/
├── build.rs              # prost-build 编译 proto 文件
├── proto/                # 16 个 Protobuf 定义文件
├── data/                 # 运行时数据（配置、账号信息）
│   ├── Plant.json        # 植物配置
│   ├── ItemInfo.json     # 物品配置
│   └── RoleLevel.json    # 等级配置
├── templates/            # Askama HTML 模板
├── src/
│   ├── main.rs           # 入口
│   ├── config/           # 游戏配置、常量定义
│   ├── net/              # 网络层（WebSocket、编解码、心跳、登录）
│   ├── services/         # 业务逻辑
│   │   ├── farm.rs       # 农场操作
│   │   ├── friend.rs     # 好友互动
│   │   ├── task.rs       # 任务系统
│   │   ├── warehouse.rs  # 背包与出售
│   │   ├── shop.rs       # 商店购买
│   │   ├── analytics.rs  # 种子效率分析
│   │   ├── push.rs       # 消息推送（Webhook/Bark）
│   │   ├── qrlogin.rs    # 二维码登录
│   │   └── ...           # 邮件、月卡、VIP 等
│   ├── worker/           # Bot 工作循环
│   ├── runtime/          # 多账号运行引擎
│   ├── store/            # JSON 持久化存储
│   ├── api/              # Web API 与 WebSocket
│   └── util/             # 工具函数
└── Cargo.toml
```

## 构建与运行

### 前置要求

- Rust 1.75+
- 游戏数据文件放在 `data/` 目录下：
  - `Plant.json` — 植物配置
  - `ItemInfo.json` — 物品配置
  - `RoleLevel.json` — 等级配置

### 构建

```bash
cargo build --release
```

### 运行

```bash
# 默认端口 3000
./target/release/qq-farm-bot

# 指定端口
ADMIN_PORT=8080 ./target/release/qq-farm-bot

# 调整日志级别
RUST_LOG=debug ./target/release/qq-farm-bot
```

启动后访问 `http://localhost:3000` 进入管理面板。

默认密码: `admin`

## 配置说明

### 自动化选项

| 选项 | 说明 | 默认值 |
|------|------|--------|
| farm | 自动农场（浇水/除草/杀虫/收获/种植） | 开启 |
| farm_push | 响应服务端土地推送 | 开启 |
| friend | 自动好友巡视 | 开启 |
| friend_steal | 偷取好友作物 | 开启 |
| friend_help | 帮助好友农场 | 开启 |
| friend_bad | 恶作剧（放虫/放草） | 关闭 |
| sell | 自动出售果实 | 开启 |
| task | 自动领取任务奖励 | 开启 |
| email | 自动领取邮件 | 开启 |
| fertilizer | 施肥模式（none/normal/organic） | none |
| fertilizer_gift | 自动使用肥料礼包 | 开启 |

### 时间间隔

| 选项 | 说明 | 默认值 |
|------|------|--------|
| farm | 农场检查间隔（秒） | 2 |
| friend | 好友巡视间隔（秒） | 10 |

## License

MIT
