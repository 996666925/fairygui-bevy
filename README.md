# fairygui-bevy

[FairyGUI](https://www.fairygui.com/) 运行时的 Bevy 实现，移植蓝本为官方
[FairyGUI-layabox](https://github.com/fairygui/FairyGUI-layabox)（MIT License）。

可以在 Bevy 项目中直接加载 FairyGUI 编辑器导出的 `.fui` 包，复现由编辑器设计的
界面、动效与交互逻辑。

## 工程结构

Cargo workspace，按「平台无关核心」与「Bevy 适配层」分层：

| crate | 说明 |
| --- | --- |
| `crates/fairygui-core` | 平台无关运行时：字节流读取、`.fui` 包解析、对象模型、全部控件与行为。**不依赖 Bevy**。 |
| `crates/fairygui-bevy` | Bevy 集成层：资产加载、对象树到实体树的生成与增量同步、输入桥接。所有易变的 `bevy_ui` API 收敛在 `backend` 模块。 |
| `crates/fairygui-bevy-macros` | `GuiExtension` 派生宏：按资源地址自动绑定应用组件与子控件引用。 |
| `crates/fairygui-build` | 构建期读取 `.fui`，生成类型化子控件、控制器页面枚举与过渡绑定，不依赖 Bevy。 |
| `crates/fairygui-demo` | 可运行示例。 |

依赖方向固定为 `fairygui-bevy` → `fairygui-core`，核心层永不反向依赖 Bevy。

## 创建控件与类型化绑定

`FairyGuiRoot` 是整个 UI 的舞台，`GuiView` 是包内组件或原生控件实例。
一个舞台可以承载多个 View；当前每个 `FairyGuiPlugin` 运行时支持一个舞台。
Root 默认跟随主窗口的逻辑尺寸，可用 `with_window(window)` 指定输入和尺寸来源，
或用 `with_size(size)` 设置固定视口、`with_position(position)` 设置舞台位置。
所有未指定父节点的 View 自动挂到显式 Root 下；不创建显式 Root 也能单独使用 View。

`commands.spawn(GuiView::...)` 返回的实体就是最终控件实体。资产异步加载完成后，
运行时将 `GObjectRef`、`GuiTransform` 等组件添加到原实体，初始化阶段添加 `GuiReady`。
替换资源会重建原生对象及导出子控件，保留 View 实体、业务组件、显式属性和 observer。

默认通过生成的绑定类型创建 View，不需要传包句柄或资源名：

```rust,ignore
commands.spawn(GuiView::new::<ui::basics::DemoWindow>());
```

`GuiView::new::<T>()` 会按照生成绑定携带的路径自动加载并持有 `.fui`，
无需手动调用 `AssetServer::load`，也无需定义 `UiAssets`。
同一路径的多个 View 共享加载结果，包加载完成后才在原实体上创建控件。
自动绑定仍通过 `register_gui_extension::<T>()` 启用。

`fairygui-build` 的 `.package("assets/ui/Basics.fui")` 会生成运行时路径
`ui/Basics.fui`。自定义目录或资产源在 `build.rs` 中明确映射：

```rust,ignore
fairygui_build::Bindings::new()
    .package_at("export/Basics.fui", "shared://ui/Basics.fui")
    .generate_to_out_dir("fairygui.rs")?;
```

也可以对单个实例使用 `.with_package_path("skins/Basics.fui")` 覆盖生成路径。
路径基于 Bevy 的资产根目录；输入不在 `assets` 目录下时，默认运行时路径为文件名。
动态选择资源时可用 `GuiView::from_url("ui://Basics/Demo_Text")`，同时支持
`ui://包名/组件名` 和 `ui://包ID组件ID`。URL 本身不包含文件路径，可配合
`.with_package_path("ui/Basics.fui")` 自动加载，或者引用已加载的包。
需要明确选择某份资产时使用 `GuiView::from_package(handle, "Main")`。

空容器使用 `GuiView::empty()` 或 `GuiView::default()`，不需要 `.fui`：

```rust,ignore
commands.spawn(GuiView::empty().with_size(Vec2::new(320., 200.)));
```

简单控件也可以直接用 ECS 创建，不需要 `.fui`：

```rust,ignore
let panel = commands.spawn(FairyGuiRoot::default()).id();
commands.spawn((
    GuiView::from_type(ObjectType::Text)
        .with_parent(panel)
        .with_position(Vec2::new(24., 24.))
        .with_size(Vec2::new(300., 40.)),
    GuiText::new("Hello ECS"),
    GuiTextFormat { font_size: 24, ..default() },
));
```

`from_type` 使用原生控件默认值，`GuiGraph`、`GuiIcon`、`GuiTextInputSettings` 等组件
可直接配置图形、外部图片和输入框。位置、窗口尺寸跟随、父节点挂载、可见状态、
事件和销毁回收与资源创建的 View 共用同一套机制；`asset`、`item_name` 和
`build_budget` 在指定 `object_type` 时不参与创建。跨包字体／内嵌图片可使用完整 `ui://` 地址。
示例：`cargo run -p fairygui-demo --example plain_ui`。

按类型创建时，Loader 的序列帧默认播放；列表和树默认按视口拉伸条目，并接收空白区域命中，
树的初始缩进为 15 像素。这些初始值由核心构造函数统一提供，直接调用 `ObjectStore::create`
也使用相同值。ECS 属性和导出实例记录仍可明确覆盖它们。

在应用的 `[build-dependencies]` 中加入 `fairygui-build`，在 `build.rs` 中配置包：

```rust,ignore
fn main() -> Result<(), fairygui_build::Error> {
    fairygui_build::Bindings::new()
        .package("assets/ui/Basics.fui")
        .generate_to_out_dir("fairygui.rs")?;
    Ok(())
}
```

```rust,ignore
mod ui {
    include!(concat!(env!("OUT_DIR"), "/fairygui.rs"));
}

// 在 Initialize 或 Sync 后绑定，owner 也可以是已经就绪的窗口拥有者。
let panel = ui::basics::DemoWindow::bind(&gui, owner)?;
commands.entity(panel.n0.entity()).observe(open_window);
// 导出子组件保持自己的类型，可继续绑定其内部字段：
let button = panel.n0.bind(&gui)?;
button.c_button.select(&mut controllers, ui::basics::Button1ButtonPage::Down)?;
// GuiView 可直接按生成类型创建；FairyGuiWindow 可使用生成的 ITEM_NAME。
commands.spawn(GuiView::new::<ui::basics::WindowA>());
let template = ui::basics::WindowA::ITEM_NAME;
```

每个包生成一个模块，每个组件生成一个可作为 ECS Component 的结构体。
子控件使用 `GuiHandle<T>`，字段名来自编辑器；导出子组件的 `T` 是对应生成类型，
内联控件使用 `binding::kind` 中的控件标记。控制器字段以 `c_` 开头，
页面生成为每个控制器独立的枚举，通过 `GuiController::select` 修改
`Query<&mut GuiControllers>`；过渡字段以 `t_` 开头，可通过句柄 `play` 播放，
或通过 `edit` 按生成的标签枚举修改。每个组件的每个过渡拥有独立的标签类型，
包含非空起点与终点标签；重复标签合并为一个枚举值，保留原版批量编辑语义。
也可以用 `register_gui_extension::<ui::basics::DemoWindow>()` 自动把绑定挂在控件视图上。

将 `Transition.fui` 加入生成列表后，可以完全通过生成的符号编辑过渡：

```rust,ignore
use ui::transition::{PowerUp, PowerUpT0Label as Label};

let power = PowerUp::bind(&gui, owner)?;
if let Some(mut transition) = power.t_t0.edit(&mut edit) {
    transition.set_value(Label::PlayNumNow, TransitionEditValue::Pair { x: 10., y: 20. })?;
    transition.set_duration(Label::PlayNumNow, 0.5)?;
    transition.set_target(Label::PlayNumNow, Some(power.value.entity()))?;
    transition.set_hook(Label::PlayNumNow, Some(42))?;
    transition.play(TransitionPlayOptions::default());
}
```

其他动画的标签类型无法传给这个编辑器。标签通知也可通过 `power.t_t0.label(&event)`
转换为同一个枚举；只接受该视图和该动画的事件，其他通知返回 `None`。
例如比较 `Some(Label::PlayNumNow)` 并结合 `event.hook.at_end` 区分起点和终点。
界面销毁、替换或动画被移除后，旧句柄的 `edit` 返回 `None`，`play` 返回 `false`。

生成器处理关键字、数字、符号、Unicode 和归一化后的重名，保留原始资源名用于绑定。
重复的原始子控件/控制器名会明确报错。跨包子组件需要一起配置 `.package(...)`。
生成结果稳定，输入变化自动重新生成，输出不变时不重写文件。

绑定会检查资源包/条目 ID、控件种类、必需子控件、控制器页面表和过渡名称及标签集合；
资源未加载或绑定与当前资源不匹配时返回 `GuiBindingError`。
句柄保存普通 ECS 实体身份；销毁或替换界面后应重新绑定，不能继续使用旧句柄。
分支或热更新改变了模板结构时也需要匹配的生成绑定；生成代码不提交进仓库。
过渡缺少或增加非空起点/终点标签时，绑定返回 `GuiBindingError::TransitionSchema`；
已保存句柄在同步后的 `state` 返回 `None`，`edit` 根据当前原生标签重新检查，防止旧 ECS 快照
掩盖资源差异。重复标签的数量和导出顺序不影响集合匹配，运行时修改值、时长和目标
也不会使绑定失效。`GuiTransitionState::label_names()` 提供排序去重后的只读标签列表。

输入与帧调度的设计见 [架构说明](docs/architecture.md)。应用可通过
`fairygui_bevy::prelude::*` 导入常用类型，将事件处理系统放入
`Update`，保证本帧点击在本帧同步到视图。`GuiClick` 等具体事件以 Bevy
entity observer 事件形式发布；`GuiInputSettings` 配置点击/拖动阈值、滚动手势灵敏度与输入窗口，
`GuiInputState` 提供悬停、指针捕获与游戏输入仲裁状态。
鼠标、键盘和根节点窗口尺寸跟随 `window` 选择的窗口；其他窗口可加入
`additional_touch_windows`，为按钮、列表和滚动等触摸交互提供独立捕获与命中路由。
额外窗口不接管文本键盘焦点，文本编辑仍使用所选窗口。

点击保存按下时的目标及祖先路径。原目标仍连接舞台时，即使抬起命中其他对象或空白，
仍点击原目标；原目标已退场时，沿抬起目标的祖先查找按下路径中最近的在舞台对象。
`visible` / `touchable` 影响新命中和 `GuiInputState` 快照，不会单独撤销已开始的点击。
窗口失焦、触摸取消和拖动仍会终止点击。

物理 `GuiMouseUp` / `GuiRightMouseUp` 先沿抬起命中对象冒泡，再依次通知尚未收到
该事件的按下路径对象；各接收者的 `target` 都保留抬起命中，GUI 外抬起时为 `None`。
共同祖先只收到一次。命中路径停止传播后，原版仍会进入第一个额外的按下接收者，
并把停止状态带入该阶段。拖拽结束通知使用保存的按下路径，不随中途重挂载改变。

`GuiMouseDrag` 也使用按下时保存的接收路径，`entity` 是当前接收者，`target` 是当前
命中的控件（GUI 外为 `None`）。停止 `GuiMouseMove` 不会阻止独立的拖动通知；停止
`GuiMouseDrag` 则结束本次拖动通知的传播。触摸仅在 `Moved` 阶段发送移动通知和更新
拖动手势；抬起坐标变化会用于释放与点击判定，不会额外启动滚动或发送一次移动。

`GuiRollOver` / `GuiRollOut` 仅通知新旧命中路径中发生变化的节点，共同祖先不重复
收到事件。按从子到父的顺序先移出再移入，每个节点直接接收自己的事件，`target`
等于 `entity`，不冒泡。停止一个节点的通知不会跳过其他节点的独立通知；鼠标和
各触摸 ID 分别维护悬停状态，触摸结束会移出其剩余悬停路径。

树文件夹点击展开沿用原版按下快照：若 `MouseDown` 之后，展开状态已被 ECS 属性、
控制器或代码改变，抬起点击保留当前状态，仍正常发布列表项点击。只有当前状态与
按下快照相同时才切换。快照由每棵树共享，后按下的文件夹会更新它；叶节点按下不
更新。展开箭头的控制器变化不会被行点击再次反向切换，模式 `2` 仍保留原版不展开行为。

弹出菜单可用 `GuiPopup::show_menu` 配置稳定名称、动作编号、图标、勾选状态和
分隔项模板；菜单项实体可绑定 `On<GuiMenuAction>`，动作在点击 100 ms 后、菜单关闭后
发布，`entity` 和 `menu` 分别指向保留的菜单项和弹层实体；也支持消息读取。
支持按名称动态编辑与增删、保留对象复用，详见 [菜单生命周期](docs/popup-lifecycle.md)。

业务系统通过 `GuiPopup` 系统参数直接管理弹出层：

```rust,ignore
use fairygui_bevy::core::popup::MenuItem;

fn open_menu(event: On<GuiClick>, mut popups: GuiPopup) {
    popups.show_menu(
        event.entity,
        GuiPopupMenu::new("PopupMenu", "PopupMenuItem", vec![
            MenuItem::action("save", "保存", 1),
        ]),
        Vec2::new(100., 200.),
    );
}
```

`show_menu` 的来源接受根拥有者、窗口拥有者或控件视图，模板名在其来源包内解析；
模板也可以使用已登记包的 `ui://` 地址。`show(entity, position)` 显示已有根/控件；
`hide(entity)` 收起该弹出层及其上层，`hide_all()` 收起全部弹出层，隐藏后保留对象和视图。
运行时保留一个菜单配置；`reopen_menu(position)` 保留勾选与动态编辑，`dispose_menu()`
回收菜单及其视图。无效坐标、实体或已就绪时无法解析的模板返回 `false`，不会替换
可用菜单；待加载时返回是否接受请求。
原生窗口通过 `FairyGuiWindow.visible` 显示和隐藏，不能作为普通 popup 重复入栈。

已就绪对象立即修改原生弹出栈，`is_open(entity)` / `is_menu_open()` 读取即时状态；
Bevy 视图在 Sync 投影。`GuiPopupState` 资源提供从底到顶的控件实体 `stack()` 和
当前菜单 `menu()`，在输入事件发布前与 Sync 结束时更新，业务可据此查询控件或挂载
observer。与 `GuiMut` 同时使用时，通过 `ParamSet<(GuiMut, GuiPopup)>` 分别借用运行时。

位置采用舞台逻辑像素，视口使用 `GuiInputSettings` 选择的窗口；无窗口应用默认
1280×720，已有舞台则沿用其尺寸。等待 `.fui` 的拥有者可提前接收显示请求，
`is_pending(owner)` 查询是否等待；资产就绪后执行。新显示请求替换同一目标的旧位置，
新菜单请求替换等待中的旧菜单。拥有者被替换、移除或销毁会取消旧请求；重新挂载后
发起的新请求属于新的拥有者配置。`hide_all()` 同时取消全部等待显示，`hide(entity)`
取消对应目标的等待显示，`dispose_menu()` 取消等待中的菜单显示。

`show_anchored(popup, anchor, direction)` 根据锚点控件当前的原生逻辑坐标放置已有
弹出层。`GuiPopupDirection::Auto` 在下方空间不足时翻到上方，`Up` / `Down`
指定方向；保留原版的横向溢出调整和向上放置时的 1 像素间隔。
锚定弹层、按钮绑定弹层和下拉框会继承锚点所在顶层界面或窗口的 `sortingOrder`，
弹层已有更高值时保留；隐藏再打开也不会降低该值。
锚点在显示请求执行时必须已创建；弹出根本身等待资产的规则与 `show` 一致。
属性组件的修改在 Sync 应用，依赖新布局的显示可放在 `GuiSchedule::AfterLayout`。
`--smoke-popup` 验证真实菜单导航、弹层开关、无效菜单项、勾选状态和视图复用；
`--smoke-chat` 覆盖表情弹层的锚点定位与页面销毁回收。

下拉框及菜单的组件、列表项和分隔项模板可使用其他已登记包的 `ui://` 地址，
嵌套子组件也按声明的源包构造并使用各自图集；依赖通过 `register_package` 登记。

核心层的内部分工：

```
binary/        大端读取器、索引表定位、两段式字符串解码
package/       六块索引表解析、条目、位图字体、序列帧、运行时注册表
object/        GObject、竞技场与对象树、脏标记、事件队列
widget/        各控件的数据与描述解析（叶子控件、容器、扩展控件、列表/树/下拉框）
scroll/        滚动容器与滚动条
transition/    过渡动画、通用补间、三十一种缓动、运动路径
text/          原版 UBB 转换、HTML/XML 样式与实体解析
geom  error                            几何与错误类型
color/  color_matrix/                  颜色类型与颜色矩阵
action  pool  root  window  popup      控制器动作、对象池、根节点、窗口、弹出菜单
drag_drop  translation  async_build    拖拽、多语言、分帧构建
```

## 环境要求

- Rust 1.98（见 `rust-toolchain.toml`）
- Bevy 0.20.1（2026-11-14 再次核实为最新稳定版，MSRV 为 Rust 1.97.1）

## 快速开始

1. 用 FairyGUI 编辑器打开 UI 工程，发布时选择 **`.fui` 二进制格式**。
2. 把导出的 `.fui` 与图集放进 `crates/fairygui-demo/assets/ui/`（详见该目录 `README.md`）。
3. 运行：

```bash
cargo run -p fairygui-demo
```

Windows 下 demo 默认使用 DX12，避免部分 Vulkan 驱动的交换链异常；仍可通过
`WGPU_BACKEND` 环境变量显式选择后端。交互回归可运行
`cargo run -p fairygui-demo -- --smoke-test`：打开真实窗口，自动点击全部 15 个
演示入口与 Basics 的 20 个子页面并返回，失败时以非零状态退出。
截图保存在工作目录的 `target/fairygui-demo-*.png`。

常规界面用 ECS 实体表达所有权。`FairyGuiPlugin` 会等资产加载完成后创建根界面，
并在组件移除或实体销毁时回收对象树和 Bevy 视图：

```rust,ignore
use bevy::prelude::*;
use fairygui_bevy::prelude::*;

// 按上面的 build.rs 配置生成 MainMenu 包的绑定。
mod ui {
    include!(concat!(env!("OUT_DIR"), "/fairygui.rs"));
}

#[derive(Component)]
struct Menu;

fn spawn_menu(mut commands: Commands) {
    commands.spawn(FairyGuiRoot::default());
    commands.spawn((Menu, GuiView::new::<ui::main_menu::Main>()));
}
```

也可以用 Bevy 自定义资产源加载包，例如 `asset_server.load("shared://ui/MainMenu.fui")`。
在添加 `AssetPlugin` 前通过 `app.register_asset_source("shared", ...)` 注册读取器；
包内图集、位图字体、序列帧及音效会保留该资产源。`ui://` 引用使用被引用包自己的资产源，
外部 URL 使用其自身的 `AssetServer` 路径。`FuiAsset::resolve_asset_path` 也可解析同目录的依赖包。
可运行示例：`cargo run -p fairygui-demo --example asset_source`。

创建时可直接设置尺寸和位置，资产就绪后会在首次布局与视图生成前应用。
下面假设已生成 `Chat` 的绑定，包由运行时自动加载：

```rust,ignore
commands.spawn(
    GuiView::new::<ui::chat::Main>()
        .with_size(Vec2::new(800., 600.))
        .with_position(Vec2::new(100., 50.)),
);
```

尺寸和位置使用逻辑像素。之后也可修改 `GuiView` 上的 `size` / `position`
（类型均为 `Option<Vec2>`），保留当前实体并更新关联布局；未改变的配置不会覆盖
直接操作或动画的结果。默认 `None` 保留导出值，已创建后改回 `None` 保留当前值。
实体上的属性组件在创建配置之后应用。当前实际几何请读取 `GuiTransform`。

需要根界面跟随窗口尺寸时，直接使用：

```rust,ignore
commands.spawn(
    GuiView::new::<ui::chat::Main>()
        .with_window_size()
        .with_position(Vec2::ZERO),
);
```

首次布局即使用窗口的逻辑尺寸，之后窗口缩放自动更新，保留根及子控件实体。
默认跟随主窗口；设置 `GuiInputSettings.window` 后跟随指定窗口。位置独立设置，
子控件通过编辑器配置的 relations 随根尺寸调整。启用时窗口尺寸优先于 `size`；
没有可用窗口时保留当前尺寸（创建时使用 `size` 或导出值）。修改
`follow_window_size = false` 可停止跟随，并恢复配置的 `size`（为 `None` 则保留当前尺寸）。

大界面可在同一个根拥有者上启用分帧构建：

```rust,ignore
commands.spawn(
    GuiView::new::<ui::basics::DemoWindow>()
        .with_build_budget(32),
);
```

`build_budget: Some(n)` 限制每次 Update 构建的对象数量，包含内联叶对象、
嵌套组件、导出的列表/树数据项及其内部列表；0 按 1 处理，默认 `None` 同步构建。`GuiBuildProgress` 在拥有者上
提供 `constructed` / `total`，`GuiMountState::Building` 表示正在构建。
完成后才添加 `GuiViewState`、生成视图并进入 `Initialize`，中间对象不进入舞台。
完成的进度快照保留；移除、销毁或替换模板会回收正在构建的全部对象。
构建中修改预算保留进度，改为 `None` 则在本次更新完成剩余构建；
尺寸、位置、窗口跟随和挂载目标使用完成时的最新配置。

列表项先进入所属列表的独立池，按资源地址 FIFO 取出；未取出的项不进入舞台，
随列表销毁一并回收。嵌套列表在首次 `Initialize` 前完整准备，递归的项模板会被拒绝。
构建中的 Loader 不会提前生成组件内容或失败提示图。

这是对象数量预算。收集描述、完成单个容器的属性绑定、动态 Loader 内容、列表排版/滚动条准备、
视图生成及字体/纹理上传仍有各自的集中工作，不承诺固定的帧耗时。
`--smoke-async-root` 在真实窗口检查构建中的隐藏、一次初始化、配置更新和视图保留。
`--smoke-async-lists` 对比同步和分帧构建的嵌套列表画面。

动态创建的组件可通过父实体直接挂进现有 FairyGUI 容器：

```rust,ignore
let child = commands.spawn(
    GuiView::from_package(assets.load("ui/Basics.fui"), "Slider_HZ")
        .with_parent(container_entity)
        .with_position(Vec2::new(20., 60.))
        .with_size(Vec2::new(240., 30.)),
).id();
```

`parent` 接受 `GuiView` / `FairyGuiWindow` 拥有者或带 `GObjectRef` 的容器视图。
位置在父节点局部坐标中；父变换、透明度、裁剪、舞台状态与输入规则自然作用于子树，
事件沿同一逻辑层级冒泡。父资产或父视图尚未就绪时等待，期间不会生成独立可见界面。
`GuiMountState`（或 `gui.root_mount(owner)`）提供等待资产、构建中、等待父目标、已挂载、
主动撤下、无效父节点、循环挂载与创建失败状态；叶对象不能作父节点。

修改 `GuiView.parent` 可以换父，位置使用新父节点的局部坐标。设为 `None` 后挂回
显式 Root（若未创建 Root 则作为独立界面）。`active=false` 暂停挂载并保留实例。
逻辑层级投影为 Bevy 的 `ChildOf`，销毁父实体会递归销毁其实体子树。
如果要在立即销毁父实体前保留某个 View，先把它的 `parent` 和 `ChildOf` 都移到新父实体，
或先完成一次 UI 同步再销毁父实体。移除 `GuiView` 本身则只清理生成的原生对象、
渲染组件及子控件，保留业务实体。
父 View 替换模板时，嵌套 View 在原实体上重建；引用导出子控件的父目标需要重新查找。

`GuiReady` 表示实例完成物化；对于 `GuiView` 和 `FairyGuiRoot`，其中的实体就是自身。
`FairyGuiWindow` 的控制实体仍通过它指向窗口表面。
`GuiQuery` 只读取 ECS 组件，可按名称或路径找到控件实体并直接挂载业务组件和 observer：

```rust,ignore
#[derive(Component)]
struct Bound;

fn bind_menu(
    mut commands: Commands,
    gui: GuiQuery,
    menus: Query<Entity, With<Menu>>,
    bound: Query<(), With<Bound>>,
) {
    for root in &menus {
        if let Some(button) = gui.child_by_path(root, "n1")
            && !bound.contains(button)
        {
            commands.entity(button).insert(Bound).observe(on_menu_button);
        }
    }
}

fn on_menu_button(event: On<GuiClick>, mut texts: Query<&mut GuiText>) {
    if let Ok(mut text) = texts.get_mut(event.entity) { text.set("Clicked"); }
}

// 新根就绪后立即绑定，并在同帧布局前应用业务配置。
app.add_systems(GuiSchedule::Initialize, bind_menu);
```

`child_by_name` 查找直属子节点，`find_by_name` 按 FairyGUI 逻辑顺序递归查找，
`child_by_path` 按 `/` 分隔的子节点名查找；都接受根拥有者或控件视图实体。

`gui.is_child_in_view(parent, child)` 查询直属控件是否与原生视口相交，也可通过
`GuiObjectInfo::children_in_view()` 获取有序结果。它使用逻辑几何、未缩放尺寸和
滚动面板当前显示偏移，包含边缘接触；不受控件显隐、舞台连接或祖先裁剪影响。
没有溢出的滚动轴不参与判断；普通非裁剪组件的子控件都在视口内。无效或非直属
目标返回 `None`。快照在 AfterLayout 前与 Sync 末尾刷新，适合在本帧布局后选择动画行。
控件上的只读 `GuiObjectInfo` 提供名称、类型、父节点及有序子节点，排除渲染辅助实体，
隐藏或暂离舞台的控件仍可查询。数据在 `GuiSchedule::AfterSync` 更新；Update 阶段读取
上一帧的快照，Initialize 可查询本帧新建的根及其逻辑控件。高级模型操作可通过
`GuiViewState` 获取底层对象 ID 和 root handle。

`GuiTransform` 提供控件的逻辑位置、未缩放尺寸、缩放、轴心、旋转与斜切；
可用 `Query<&GuiTransform>` 查询视图实体，或用 `gui.transform(root_or_view)` 读取。
坐标相对 FairyGUI 逻辑父节点，旋转和斜切以度为单位，不包含滚动偏移、轴心补偿
或祖先变换，也不依赖 Bevy 布局是否已完成。例如根界面居中只需查询 ECS：

```rust,ignore
fn center_root(transforms: &mut Query<&mut GuiTransform>, view: Entity, viewport: Vec2) {
    if let Ok(mut transform) = transforms.get_mut(view) {
        transform.position = (viewport - transform.size) * 0.5;
    }
}
```

几何状态在 Sync 末尾更新，包含本帧修改、控制器、分组和动画引起的变化，
未变化时不会触发 `Changed<GuiTransform>`。通过 `set_pivot { pivot, as_anchor }`
可同时配置比例轴心与锚点定位。`GuiFont` 资源也在根构建前同步，首帧和后续动态
界面会直接使用配置的字体，无需业务系统手工调用 `GuiRuntime::set_font`。

控件层级通过可变组件 `GuiSortingOrder(i32)` 设置。`0` 表示普通子节点，
非零优先级按升序排在普通节点之后；负值归零，相同优先级的新增或变更节点
排在已有同优先级节点之后。它只影响同一逻辑父节点下的顺序。

```rust,ignore
fn prioritize(mut priorities: Query<&mut GuiSortingOrder>, button: Entity) {
    if let Ok(mut priority) = priorities.get_mut(button) {
        priority.0 = 10;
    }
}

fn reorder(mut gui: GuiMut, button: Entity, sibling: Entity) {
    if let Some(mut object) = gui.get_mut(button) {
        object.set_child_index(0);
    }
    gui.swap_children(button, sibling);
}
```

`set_child_index` 将普通控件移动到指定索引，超出普通节点区域会收拢到该区域末尾；
有非零优先级的控件忽略此操作。`set_child_index_before` 的索引以移动前的子节点序列为准，
向后移动时先减一。`GuiMut::swap_children(first, second)` 按原版的两次索引设置执行，
并遵守双方的排序限制。两个参数均接受视图实体或当前根／窗口拥有者；未就绪、
已换模板或销毁的拥有者、非兄弟节点及无顺序变化返回 `false`。交换立即生效，
同步后刷新查询与绘制顺序。独占系统可用 `World::gui_swap_children`。
`gui.child_index(entity)`、`gui.sorting_order(entity)` 和 `GuiObjectInfo::children()`
提供同步后的逻辑层级。绘制顺序和鼠标命中同时更新，保留已有实体及 observer；
列表选中项随对象保留，并更新其索引。`GuiSortingOrder` 可随等待资源的根拥有者一起挂载。
`--smoke-child-order` 使用重叠按钮验证优先级、重排、交换和真实点击目标。

按钮的 `linkedPopup` 使用实体引用组件，按下时自动切换普通弹层或窗口：

```rust,ignore
let mut source = GuiView::from_package(assets.load("ui/Basics.fui"), "Component12");
source.active = false;
let popup = commands.spawn(source).id();
commands.entity(button).insert(GuiButtonPopup(Some(popup)));
```

组件可挂在按钮视图或按钮根拥有者上；视图配置优先。目标接受控件视图、根拥有者和
窗口拥有者，未加载时等待，模板替换后自动重绑。自引用、舞台或无效目标不生效。
`GuiButtonPopup(None)` 禁用绑定；移除组件解除该组件管理的绑定，移除视图配置后
恢复拥有者配置。绑定在当前指针输入前应用；打开后保留原版定位、弹层栈和窗口
切换规则，隐藏及再次打开复用同一视图。关联窗口被其他窗口盖住时先显示并置顶，
处于最上层时才隐藏，与直接调用 `toggle_window()` 使用同一逻辑。
`--smoke-popup` 验证实际点击、实体绑定及弹层排序继承。

程序触发按钮的内部点击行为使用 `gui.get_mut(button).unwrap().fire_click(true)`。
它按当前模型配置切换 Check/Radio 选择，并在改变选择时发布 `GuiStateChanged`，
不合成指针按下、不发送 `GuiClick`，也不打开绑定弹层。Common 按钮传入 `true`
时显示原版 100/200 毫秒按下／恢复反馈，`false` 关闭反馈。隐藏或禁用交互不阻止
程序调用；非按钮返回 `false`，未就绪或失效拥有者无法取得编辑器。ECS 设置应先同步，
或通过同一 `GuiObjectMut` 直接修改设置后调用。`--smoke-button-fire` 验证实际反馈和视图复用。

容器的绘制顺序通过 `GuiRenderOrder` 修改，与逻辑层级分开：

```rust,ignore
fn render_order(mut containers: Query<&mut GuiRenderOrder>, view: Entity) {
    if let Ok(mut order) = containers.get_mut(view) {
        order.order = ChildrenRenderOrder::Arch;
        order.apex_index = 2;
    }
}
```

`Ascent` 按逻辑顺序绘制，`Descent` 倒序绘制；`Arch` 先正序绘制 apex 之前的节点，
再倒序绘制剩余节点，使 apex 最后绘制。原始 apex 保留在组件中，绘制时限制在
`0..=子节点数`；负值等同倒序，超出末尾等同正序。隐藏或无显示对象的子节点仍占
逻辑索引，apex 以该索引为准。绘制设置不会修改 `GuiObjectInfo::children()`、
关联、控制器目标或列表选中索引；Bevy 的局部层级及实际点击目标同步变化。

普通容器、按钮、列表、树及其他组件派生控件共用这套设置。`GuiRenderOrder` 可随
根拥有者一起声明初始值；即时操作也可用 `GuiObjectMut::set_children_render_order`
和 `set_apex_index`。虚拟列表在拱形模式下继续按视口中心自动选择 apex，并同步回
组件；未修改的属性不会覆盖该结果。滚动条始终位于内容上方，刷新头尾保留在内容
下方。`--smoke-render-order` 验证三种模式、隐藏 apex、边界 apex 和真实点击目标。

普通业务逻辑和消息读取直接使用 Bevy 的 `Update`，无需指定 FairyGUI 的 system set。
插件在 Update 前处理输入并派发事件，在 Update 后推进动画、构建视图和同步属性。
因此 Update 中通过 Commands 创建的根、插入的属性和 observer 都能进入本帧同步。
需要特殊时机时使用 `GuiSchedule`：

| 调度 | 使用场景 |
| --- | --- |
| `BeforeInput` | 当帧命中测试前调整输入策略 |
| `Initialize` | 为刚创建的视图绑定事件、配置列表和初始属性 |
| `AfterLayout` | 读取 FairyGUI 逻辑布局、装饰已生成的列表行 |
| `AfterSync` | 读取最终快照和已投影的组件；这里的修改下一帧同步 |

这些调度每帧运行；只初始化一次时用 `Added<GuiReady>` 或自己的标记组件。
`AfterLayout` 和 `AfterSync` 均早于 Bevy 的 PostUpdate，物理布局测量应使用
`PostUpdate` 并排在 `bevy::ui::UiSystems::Layout` 之后。

```rust
app.add_systems(Update, update_ui)
    .add_systems(GuiSchedule::Initialize, bind_controls)
    .add_systems(GuiSchedule::AfterLayout, decorate_rows);
```

新建视图的绑定和初始配置放入 `GuiSchedule::Initialize`：此时根视图、逻辑子控件和
几何/文本快照已就绪，列表与树的数据尚未准备。此阶段挂载的 `GuiListContent`、
`GuiVirtualList`、`GuiTreeContent` 会在同帧生成行，随后 `GuiSchedule::AfterLayout`
可读取完成布局的行快照并修改组件。demo 的菜单、关闭按钮、演示页和动态子页通过
Initialize 完成初始定位与绑定，首次绘制就使用业务配置。普通文本在 Bevy 完成本帧测量后
同步逻辑与物理内边距，首批字形就按正确位置绘制；`--smoke-first-frame` 在每个
视图首次完成布局的帧检查位置和文本对齐，并实际打开 Basics 的 Button 页面、
ListEffect、LoopList 和 TreeView，检查首帧内容、图标、缩放及动画状态。

`GuiSpace`（`gui.space(entity)`）提供原生逻辑坐标转换，也可直接调用
`gui.local_to_global`、`global_to_local` 及对应的 `_rect` 方法。转换包含祖先变换、
锚点轴心、边距、当前滚动显示偏移和虚拟列表对齐，不依赖 Bevy 布局或窗口 DPI。
矩形遵循原版两角转换，镜像/旋转可能保留负宽高；不可逆变换返回 `None`。
快照随逻辑几何在 AfterLayout 前和 Sync 末尾刷新，未变化时保留变更标记。

`GuiText::value()` 或 `gui.text(entity)` 读取 FairyGUI 原始文本：按钮返回基础标题，
标签和下拉框转发到标题子控件；输入框返回已提交内容，不含提示文字、密码掩码、
IME 预编辑或翻译/UBB 渲染结果。无文本属性的控件没有 `GuiText`。
`GuiDisplay`（也可用 `gui.display(entity)`）分别提供显式显隐、控制器/分组显示状态、
舞台连接状态、本地/祖先累积透明度、置灰和输入开关。`display_visible()` 是本地
显示状态，不包含祖先显隐、裁剪或遮挡；隐藏和离开舞台也是独立状态。

文本和显示状态会在发布输入事件前、Sync 结束时各刷新一次，因此 observer 能读取
本帧输入刚提交的值，再修改组件在同帧更新其他控件。没有变化时保留 ECS 变更标记。
`GuiDisplay::touchable` 修改输入开关。富文本链接消息 `GuiLink.entity`
直接提供原始目标的控件实体，可据此查询、修改或匹配业务组件。

列表和树可在控件实体上直接监听 `GuiListItemClick`，无需扫描全局消息或读取选择：

```rust,ignore
commands.entity(list).observe(on_item);

fn on_item(event: On<GuiListItemClick>, gui: GuiQuery) {
    info!("item {}: {:?}", event.index, gui.text(event.item));
}
```

`entity` 是列表/树视图，`item` 是实际点击的行实体，`index` 是点击时的逻辑数据索引，
循环列表也不暴露内部记录索引。事件在选择处理后发布一次，不冒泡；禁用选择或
点击取消选中也会发布，保留 Shift/Ctrl、指针位置和触摸 ID。也可通过
`MessageReader<GuiListItemClick>` 消费同一通知。虚拟行可能在后续帧复用，保存数据
身份时使用本次 `index`，不要从稍后的行状态反推。

`GuiLoaderState` 是 Loader 视图上的只读组件，也可通过 `gui.loader(entity)` 查询
`Empty`、`Loading`、`Ready` 或具体失败原因。URL 改变时不会继续暴露旧 URL 的失败
结果；状态在 Publish 前、AfterLayout 前和 Sync 末尾投影，未变化时保留变更标记。

业务直接按类型订阅事件，不需要在回调中判断 `kind`：

| 操作 | observer 参数 |
| --- | --- |
| 点击、双击、右键点击 | `On<GuiClick>`、`On<GuiDoubleClick>`、`On<GuiRightClick>` |
| 按下、拖动、松开 | `On<GuiMouseDown>`、`On<GuiMouseDrag>`、`On<GuiMouseUp>` |
| 触摸开始、移动、结束 | `On<GuiTouchBegin>`、`On<GuiTouchMove>`、`On<GuiTouchEnd>` |
| 悬停进入、离开 | `On<GuiRollOver>`、`On<GuiRollOut>` |
| 位置、尺寸变化 | `On<GuiXyChanged>`、`On<GuiSizeChanged>` |
| 按钮、下拉框、滑块的值变化 | `On<GuiStateChanged>` |
| 滚动、滚动结束 | `On<GuiScroll>`、`On<GuiScrollEnd>` |
| 下拉刷新、上拉刷新 | `On<GuiPullDownRelease>`、`On<GuiPullUpRelease>` |
| 输入、提交变化、回车 | `On<GuiInputEvent>`、`On<GuiChange>`、`On<GuiEnter>`，`value()` 读取原始提交文本 |
| 富文本链接 | `On<GuiLink>`，`href` 读取原始链接地址；同时保留 `GuiLink` Message 和 `GuiLinkEvent` 通知 |
| 窗口显示、隐藏 | `On<GuiWindowShown>`、`On<GuiWindowHide>` |
| 控件拖动生命周期 | `On<GuiDragStart>`、`On<GuiDragMove>`、`On<GuiDragEnd>` |
| 自定义通知 | `On<GuiCustomEvent>`，`name()` 读取名称 |

全部类型由 prelude 和 `fairygui_bevy::events` 导出。一次原生通知只触发对应的类型，
没有额外的通用 observer 事件流；`GuiEvent` 是具体事件共享的数据结构。

`GuiDoubleClick` 在同次普通点击及控件内置处理之后独立冒泡，不重复切换按钮或列表选择。
`event.click_count()` 返回物理点击次数（1 或 2），`event.is_double_click()` 判断双击；
普通点击、双击、右键点击及 `GuiListItemClick.event` 保留这一信息。右键不另发 `GuiDoubleClick`。
按原版释放规则，间隔严格小于 350 ms 且横纵距离各小于 10 像素时计数为 2，
连续第三次点击仍为 2，判定不要求前后命中同一对象。鼠标按键共用历史，不同窗口和触摸 ID 隔离，
使用实际时间；既有拖动取消、模态与命中规则继续约束点击。详见 [按钮交互](docs/button-interaction.md)。

冒泡的 `event.entity` 表示当前接收实体，`target` 是原始目标的视图实体（没有
对应视图时为 `None`）。可沿 `GuiObjectInfo::parent()` 判断点击是否来自某个子控件，
无需借用运行时解析原生对象 ID。

冒泡使用 Bevy 的同一次事件传播，业务 observer 可停止后续祖先投递：

```rust,ignore
fn on_child(mut event: On<GuiClick>) {
    event.propagate(false);
}
```

当前实体上的其他 observer 仍会执行；载荷修改会被后续祖先看到。每次派发独立，
相同事件重复触发也互不影响。路径在输入时按 FairyGUI 逻辑树保存，保留 grip/箭头的
原生截断位置，之后换父节点或渲染辅助节点不会改变这条路径；没有视图的接收者跳过。
这是对通知传播的控制，不会撤销输入阶段已完成的按钮/列表选择，也不会取消另行发布的
`GuiListItemClick`、`GuiTextInput` 或 `GuiLink`。按钮选择、列表选择和控件值在发布通知前
刷新，observer 对组件的修改仍在同帧 Sync 生效。
`GuiClick::new(entity, object_id)` 等构造器创建只投递给一个实体的直接通知。
业务自定义通知可直接指定实体，无需取得原生对象 ID：

```rust,ignore
fn notify(mut gui: GuiMut, target: Entity) {
    gui.dispatch_custom(target, "saved", GuiEventData::Text("slot-1".into()));
}

fn on_saved(event: On<GuiCustomEvent>) {
    info!("{}: {:?}", event.name(), event.event.data);
}
```

`dispatch_custom` 接受控件视图、根或窗口拥有者；未就绪、已换模板或销毁的目标返回
`false`，不会延迟重试。派发时按当前模型保存逻辑冒泡路径，在下一次
输入事件派发阶段发布一次 `GuiCustomEvent`，后续换父节点不会改变该路径。
在 Publish 阶段的 GUI observer 中派发的新通知会在下一帧发布，传播控制互相独立。
该操作只发送通知；
业务自定义的 Bevy 事件仍可直接使用 `Commands::trigger`。独占系统使用
`World::gui_dispatch_custom`，载荷类型 `GuiEventData` 由 prelude 导出。
`--smoke-observer-events` 验证实际复选框点击、停止/继续冒泡、共享载荷和同帧文字更新。

`GuiInputState::hovered()`、`captured()`、`captured_touch(id)` 和
`hovered_touch(id)` 都返回控件视图 `Entity`，可直接用于 ECS 查询。`captures()`
提供左右鼠标键及各触点的独立捕获快照，顺序为左键、右键、触摸 ID 升序；
`capture(GuiPointerId::Mouse(MouseButton::Left))` 或 `GuiPointerId::Touch(id)`
可查询指定指针的来源窗口、目标、当前命中实体、起始/当前位置、拖动及点击抑制状态。
坐标单位为窗口逻辑像素；`suppresses_click()` 表示拖动阈值或业务拖拽取消了点击，
抬起时的命中条件仍独立检查。状态在 Input 后、AfterLayout 前及 Sync 末尾刷新；
隐藏、模态阻挡或销毁的目标会从公开快照中排除，未变化时保留资源变更标记。
`wants_pointer_input()` / `wants_keyboard_input()` 可用于游戏输入仲裁，即使逻辑
捕获目标暂时还没有对应视图，GUI 仍会保留对该指针的占用。
切换输入窗口会结束旧窗口的捕获，抬起通知保留旧窗口的最后位置，不会把新窗口的
坐标作为旧控件的拖动输入。

嵌套滚动在指针超过本地轴的拖动阈值后选择面板。横纵方向竞争时按主要位移方向
处理，同方向优先最近面板；取得拖动权后保持到松手。鼠标和触摸使用相同规则。
`GuiScrollState::is_dragging()` 提供当前状态；
`GuiInput::cancel_scroll_drag(entity)` 取消该面板当前和等待中的指针拖动，
不产生惯性、吸附或下拉释放，并保留已发起的程序滚动动画。

ScrollPane 示例通过 `GuiVirtualList` 配置 1000 行，竖向拖动列表、横向滑出每行的
Stick/Delete 按钮。虚拟行重新绑定数据时通过 `GuiListItem::set_scroll_position`
重置横向位置；点按钮会更新右侧文字，在其他位置按下会收回已展开行，并取消
展开行与外层列表的拖动。`--smoke-nested-scroll` 验证实际拖动、按钮点击、回收重绑与销毁。

输入框通过 `GuiInput` 系统参数直接获取和释放焦点：

```rust,ignore
fn focus_editor(_: On<GuiClick>, mut input: GuiInput, editor: Single<Entity, With<MyEditor>>) {
    input.focus(*editor);
}

fn keep_editing(event: On<GuiEnter>, mut input: GuiInput) {
    input.prevent_submit(event.entity);
}
```

`focus(entity)` 接受已就绪的根/窗口拥有者和控件视图，复合控件转发到输入标题。
目标不存在、资产未就绪、隐藏、离台、被模态遮挡或输入窗口未激活时返回 `false`，
保留当前焦点，也不会留下等待重试的请求。`blur()` 立即结束 GUI 编辑会话，并保留
其他 Bevy 控件的焦点；它也取消尚未完成的 GUI 焦点获取。`prevent_submit(entity)`
在输入框的 `GuiEnter` observer 中取消本次回车后的失焦，没有待提交回车时返回 `false`。
`cancel_scroll_drag(entity)` 直接取消该面板的拖动，与焦点无关。

调用立即更新 Bevy `InputFocus`、原生编辑会话和输入路由；同帧的多次焦点切换各自
产生真实的 FocusIn/Change/FocusOut。`GuiInput::focused_entity()` 读取即时焦点，
`GuiInputState::focused_entity()` 是输入阶段与 Sync 结束时刷新的快照。IME 窗口状态
和光标位置在 PostUpdate 同步。可在 Update、Initialize、AfterLayout 中调用；与
`GuiMut` 同时使用时通过 `ParamSet<(GuiMut, GuiInput)>` 分别借用运行时。

位图字体和带样式的输入框也支持聚焦编辑：聚焦时按原版机制切换到普通编辑层，
失焦后恢复位图或富文本显示。标记按原始字符串编辑，位图编辑使用配置的普通 GUI 字体；
密码框继续只显示遮罩。切换保留逻辑对象、实体和应用子节点，活动编辑中的字体／样式修改保留选区与 IME。
首次鼠标／触摸点击按新编辑布局定位，程序聚焦在键盘／IME 分发前准备编辑器。
`--smoke-input-presentations` 覆盖这几种显示方式的切换、选区绘制和提交。
同一系统还直接访问 `InputFocus`、`EditableText`、`Text`、`FontCx`、`LayoutCx`、修改 `GuiText` 或 `Window` 时，也要通过
`ParamSet` 分开借用这些共享状态。
通过 `GuiInput` 操作光标和选区，业务层无需访问 `EditableText`：

```rust,ignore
input.set_selection(editor, GuiTextSelection::new(4, 1)); // 反向选择
input.set_caret_position(editor, 2);
input.select_all(editor);
let selection = input.selection(editor); // anchor / focus；range() 返回排序后的范围
let selected = input.selected_text(editor);
```

与原版一致，设置选区会聚焦输入框，索引按原文的 UTF-16 单元计算；密码框也使用原文索引，
`selected_text` 返回原文而不是遮罩字符。超出范围的索引会截断，代理对内部的索引向前移到字符边界，
编辑器再将端点移到有效光标位置；`selection()` 返回实际端点并保留方向。
设置立即生效；同帧已写入的 `GuiText` 及通过 `GuiMut` 修改的文本会先同步到编辑器，
支持输入框、复合标题及根／窗口拥有者上的文本写入。复合标题按从外到内顺序消费，
内层显式写入优先；消费后的属性不会在后续同步中重放，覆盖更新的原生文本。
已就绪拥有者首次附加 `GuiText` 时也可立即设置选区，无需再等一帧建立属性基线。
位图／富文本画布首次激活时，设置请求会在后续 GUI 同步阶段准备编辑层后应用，
因此该阶段之前的选区查询可能返回 `None`；失焦会取消尚未应用的请求。
`Commands` 中尚未应用的组件写入需要先等待 deferred 应用。旧的指针／导航操作不会覆盖新选区，
等待中的键入或粘贴会作用于新选区。设置操作返回是否接受，未就绪、不可聚焦及活动／等待中的 IME
组合输入返回 `false`；活动组合输入期间，选区和选中文本查询返回 `None`，保留预编辑。
只读输入仍可选择文本，设置选区不会产生 `GuiInputEvent`。失焦时清理当前组合输入及选区。
输入框的字形、光标和选区统一由编辑器布局生成，避免静态文本布局覆盖拖选高亮。
鼠标与触摸按 UI 相机视口换算选区坐标，失焦会结束本次拖选归属，重新聚焦不会恢复旧拖选。
`--smoke-text-selection` 验证正反向拖选、中文/密码选区、按住不动、松开、改尺寸与全选，
并比较相机视口偏移前后的选区范围，检查按住鼠标失焦后的选区清理。
拖选越过输入框边缘后，按指针超出距离持续滚动文本；回到框内或松开后停止。
普通单行、密码和多行输入均沿当前文本视口扩展选区，鼠标与触摸捕获共用该行为；
密码输入的滚动与点击使用遮罩字形的坐标，避免原文字宽度造成跳动。
`cargo run -p fairygui-demo -j 1 -- --smoke-input-events` 单独验证输入约束测试后的编辑器销毁与新会话，
覆盖实际键盘/IME 分发、只读与密码输入、Enter/Change/FocusOut 顺序及取消提交；成功后自动退出。
`--smoke-input-properties` 验证真实键盘/IME、直接焦点和回车取消，
`--smoke-input-selection` 验证普通、密码和多行输入的直接选区、UTF-16、全选、重聚焦及光标滚动，
`--smoke-nested-scroll` 验证直接取消滚动手势时保留程序滚动动画。

Label 实例的标题、图标、颜色、字号及输入属性会在 FUI 构建期转发到实际标题字段，
支持标题为嵌套 Label／Button 的情况。导出的提示文字、restrict、最大长度和密码
设置会进入 `GuiTextInputSettings`；null／零值／false 保留模板配置，空字符串显式清空。
显式数字／URL 键盘类型会先取消模板密码类型，随后为 true 的密码标记可再次开启遮罩。
这些实例覆盖只在构建时应用，之后通过 ECS 修改的设置不会被旧实例数据重新覆盖。
键盘类型编号保留在核心输入数据中；当前 Bevy 桌面输入后端尚未提供移动软键盘类型切换。

`GuiTextInput` 的目标 observer 在 Publish 阶段触发，不冒泡；`value` 为已提交的
原始文本，密码框也不会用遮罩字符替代。需要集中记录时仍可通过消息读取。

Chat 示例通过页面组件拥有消息和表情面板，Send 按钮、输入框与表情列表各自
绑定 observer。支持按钮/回车发送、首条回复与后续随机回复、100 条历史上限、
左右行模板和富文本表情；发送前处于底部才继续跟随滚动。表情面板在按钮上方
显示，选中表情追加标签并保留面板，点击外部关闭；页面销毁时一并回收。
`--smoke-chat` 验证实际菜单、键盘、按钮、表情选择、历史滚动及关闭重开。

拖放也由实体驱动。在源控件上添加 `GuiDragSource`，目标上添加 `GuiDropTarget`
并绑定 observer，即可在鼠标或触摸超过拖动阈值后搬运数据：

```rust,ignore
commands.entity(source).insert(GuiDragSource {
    icon: Some("ui://package/item".into()),
    data: Some("inventory:42".into()),
});
commands.entity(receiver).insert(GuiDropTarget).observe(on_drop);

fn on_drop(event: On<GuiDrop>) {
    // event.entity 是接收者，event.source 是源控件实体。
    info!("drop {:?} from {:?}", event.data, event.source);
}
```

源和目标组件可添加在控件视图、`GuiView` 或 `FairyGuiWindow` 拥有者上，
拥有者配置等待资源并跟随模板替换；同一对象的视图配置优先，移除后恢复拥有者配置。
释放时最近的目标祖先接收一次 `GuiDrop`，事件发给声明 `GuiDropTarget` 的实体，
可直接在拥有者上绑定 observer。`GuiDrop.source` 与 `GuiDragState.source()` 仍为实际源视图；
`GuiDragState.target()` 对应声明目标组件的实体。
拥有者上的 `GuiDragSource` 同样优先于 `GuiDraggable` 移动控件自身。
可选图标使用原生 100×100、中心轴心、不接收输入的 Loader，结束或取消后回收。
`GuiDragState` 资源提供源、临时图标、当前目标、数据和所属触摸 ID；
业务系统或 observer 可使用 `GuiDrag` 参数直接调用 `start(source, configuration, touch_id)`
和 `cancel()`，方法立即执行并返回是否成功，不发送命令消息。配置使用 `GuiDragSource`；
`touch_id = None` 选择鼠标，`Some(id)` 选择对应手指。源须包含仍在捕获中的按下目标，
未加载、已销毁或不允许交互的源、无关或已松开的指针以及已有拖放都会返回 `false`。
`is_dragging()` 可立即读取调用结果；`GuiDragState` 在 Publish/Sync 更新。
取消立即释放原生图标，图标实体在 Bevy 应用延迟工作时销毁。
与 `GuiMut` 同时使用时通过 `ParamSet` 分别借用，避免重复可变借用运行时。

```rust,ignore
fn begin(event: On<GuiMouseDown>, mut drag: GuiDrag) {
    drag.start(event.entity, GuiDragSource {
        icon: None,
        data: Some("inventory:42".into()),
    }, event.event.touch_id);
}
```

源销毁、隐藏、离台或被模态界面阻挡时自动取消；取消后需重新按下才会自动开始。
`GuiIcon` / `gui.icon(entity)` 读取原生图标地址，`set_icon` 修改图标，空字符串清除。
Basics 的 b→c 拖放使用这套接口，`--smoke-drag-drop` 可运行真实窗口专项回归。

移动控件本身使用 `GuiDraggable`；自由拖动不创建代理，边界可指定舞台矩形或另一个
控件实体的区域：

```rust,ignore
commands.entity(free).insert(GuiDraggable::default());
commands.entity(bounded).insert(GuiDraggable {
    bounds: Some(GuiDragBounds::Control(bounds_entity)),
});
```

也可在创建根／窗口拥有者时同批挂载 `GuiDraggable`，等待资源并自动跟随新模板视图。
视图配置优先，移除视图配置后恢复拥有者配置；移除最后一份配置会结束拖动。
顶层根直接按全局坐标移动，嵌套根保持父节点局部坐标。`GuiObjectDragState` 同时提供在
拥有者和实际视图上；拖动事件仍由实际视图发出并沿逻辑树冒泡。

`GuiDragBounds::Stage(rect)` 使用固定舞台逻辑坐标；`Control(entity)` 随边界控件的
位置、尺寸、缩放和坐标变换更新，接受视图、根拥有者或窗口拥有者。
边界未就绪时等待；换模板、移除配置或销毁后取消正在进行的拖动，新边界就绪后需重新按下。
`GuiObjectDragState` 提供拖动中和所属触摸 ID；在控件上观察
`GuiDragStart`、`GuiDragMove`、`GuiDragEnd` 响应生命周期。超过阈值时记录
起点，从后续位移开始移动，位置遵循原版整数取整，超大控件固定到边界起点。
移除组件或失去输入资格会结束拖动；同一控件只允许一个指针操作。Basics 的 A
自由拖动、D 边界拖动也通过这些组件绑定。

窗口标题栏拖动与控件本体共用移动逻辑：跨过阈值时记录起点，后续位移才移动窗口，
并使用当前父级坐标变换。跨过阈值时只启动拖动，不发送窗口移动通知；可以在
标题区域的 `GuiDragStart` 中调用 `GuiObjectDrag::stop(window)` 取消。窗口视图发出
`GuiDragMove` / `GuiDragEnd`；`GuiWindowState` 和 `GuiObjectDragState` 同步反映拖动状态。
`GuiObjectDrag::stop(window)` 可以停止等待阈值或正在进行的标题栏拖动。
拖动期间通过 `GuiTransform.position` 或 `GuiMut` 修改位置，会立即更新拖动参考矩形；
后续移动使用新矩形和自起拖以来的指针位移。拖动本身写入的位置不会重复累加到参考矩形。

主动拖动控件本体使用 `GuiObjectDrag`，接受控件视图、根拥有者和窗口拥有者，
无需预先挂载 `GuiDraggable`，也不要求先按住该控件：

```rust,ignore
fn begin_move(event: On<GuiMouseDown>, mut drag: GuiObjectDrag) {
    drag.start(event.entity, event.event.touch_id);
}

// 可在普通系统或观察者中调用：
// drag.start(control, None);      // 使用当前鼠标位置
// drag.start(control, Some(id));  // 使用当前活动手指，包括在 GUI 外按下的手指
// drag.is_dragging(control);      // 立即读取状态
// drag.stop(control);            // 立即停止
```

主动开始直接记录当前位置，从下一次指针移动开始生效，不等待阈值，也不发送
`GuiDragStart`；`stop` 不发送 `GuiDragEnd`。正常松手、窗口失焦、对象失效或被新的
主动拖动替换时会结束并发送 `GuiDragEnd`。存在 `GuiDraggable` 时沿用其当前边界，
不存在时自由移动；与拖放代理互斥。被接管的按压不会在松手时触发点击。
`GuiObjectDragState` 和 `GuiInputState` 同步发布主动拖动的状态及指针归属。
未就绪的对象、失效的拥有者别名、不可用的指针或非法边界使 `start` 返回 `false`，
不会打断已有拖动；与 `GuiMut` / `GuiDrag` 或可写根、窗口查询一起使用时放进 `ParamSet`。
`--smoke-object-drag` 提供真实窗口和布局回归。

滚动容器上的 `GuiScrollSettings`（或 `gui.scroll_settings(entity)`）提供可写的滚轮开关、
步长、条目吸附、触摸拖动、回弹、惯性开关与减速率。直接修改组件字段，插件会在处理输入前同步。
需要影响当帧输入的业务系统应放在 `GuiSchedule::BeforeInput`，例如 `app.add_systems(GuiSchedule::BeforeInput, configure_scroll)`：

```rust,ignore
fn configure_scroll(mut panes: Query<&mut GuiScrollSettings>) {
    for mut pane in &mut panes {
        pane.mouse_wheel_enabled = true;
        pane.scroll_step = 30.;
        pane.touch_effect = true;
    }
}
```

只修改需要调整的字段可保留导出配置及原生运行时的其他修改。`scroll_step = 0` 恢复配置默认值，
负数反转滚轮方向，行滚轮移动两倍步长；减速率必须是 0～1 之间的有限值（不含端点）。
配置修改不主动移动视口或重启补间；位置与播放状态仍从只读 `GuiScrollState` 查询。
`inertia_disabled = true` 使后续拖动松手不再按速度继续滑行，越界回弹和条目/分页吸附仍生效；
切换开关不会中断已开始的动画，也不会取消当前拖动。
也可在 `GuiView` 加载前附加设置组件，或使用直接方法 `set_scroll_settings`。
`page_controller` 设置当前父对象上的分页控制器名称，`None` 解绑；无效名称保留旧绑定。
绑定本身不移动视口、不切换控制器页；后续控制器切页驱动分页，滚动也会更新控制器。
移动容器会保留原控制器身份，修改其他滚动设置不会误绑新父节点的同名控制器。

滚动容器上的只读 `GuiScrollState`（或 `gui.scroll(entity)`）提供逻辑目标位置、
动画当前显示位置、视口/内容尺寸、最大位置、两种位置对应的进度比例及当前页。
它在输入事件发布前和 Sync 结束时更新，没有滚动容器的对象不带该组件。
`scroll_to { position, animated }` 按原生分页/条目对齐规则滚动；
`set_scroll_percentage { percentage, animated }` 将比例限制在 0～1，并在执行时读取
实际范围，因此到顶部/底部无需业务代码提前计算尺寸：

```rust,ignore
gui_edit.edit(list_entity, |object: &mut GuiObjectMut| object.set_scroll_percentage(Vec2::Y, false));
```

同一刷新阶段的 `scroll_to`、比例与分页请求会合并，逻辑目标位置立即更新，吸附与显示位置在
插件刷新时统一计算；其中只要有一次有效的非动画请求，整批就立即定位。滚动事件回调中再次
修改位置会在同帧生效，不会重复派发该次刷新通知。低层直接使用 `ObjectStore` 时可调用
`advance_scrolls(0.)` 仅提交刷新，正时间还会推进动画。无动画的 `scroll_to_view` 保留原版同步刷新。

`scroll_to_view { rect, animated, set_first }` 把内容坐标中的矩形滚入视口；
`set_first` 为真时优先对齐矩形起点，最终位置仍受分页、条目吸附和边界约束。
已有控件可直接按实体定位，无需业务代码计算矩形：

```rust,ignore
gui.scroll_object_to_view(container, target, true, false);
```

两个参数均接受控件视图、根或窗口拥有者；操作立即读取当前逻辑几何，返回滚动请求是否
改变。目标需要有逻辑父节点，未就绪、失效实体、不可逆坐标变换或非滚动容器返回 `false`。
直属目标使用未变换的逻辑外框，嵌套目标按原版从其父节点转换矩形两角，包含当前显示
滚动偏移；目标自身缩放不参与直属外框计算。动画先设置逻辑终点，再逐帧更新显示位置。
独占系统使用 `World::gui_scroll_object_to_view`；离屏虚拟行仍用 `scroll_list_item_to_view`
的逻辑索引。`--smoke-scroll-view` 验证实体定位后的动画、可见行、裁剪和实际点击。
需要查询行的内容坐标矩形时，`ObjectStore::virtual_item_rect(list, index)` 可读取缓存的虚拟行几何，
无需实例化离屏行；循环列表返回当前六倍记录周期中的矩形。
原有 `set_scroll_position` 直接设置
位置，允许选择是否越界；动画是否进行中可通过 `is_animating()` 查询。

`GuiTransitions` 提供控件上全部过渡的 ECS 快照；`gui.transition(entity, "t0")`
可读取播放中、暂停、反向、时间、导出时长、速度及播放编号。状态在 Publish 前和
Sync 末尾更新。`play_transition_with_options { name, options }` 支持延迟、区间、
重复次数和反向播放，与核心 `TransitionPlayOptions` 使用同一规则。

自然播放结束通过 `GuiTransitionComplete { entity, transition, play_generation }`
通知，包含所有重复及等待中的嵌套任务；同帧开始并结束的短过渡也会通知。
停止、重播替换、离开舞台和销毁不会伪造自然完成。业务可比较当前状态的
`play_generation()`，避免把旧一次播放的完成消息用于新一次播放。
消息在本帧投影结束时发布。`Update` 系统在下一帧读取，`GuiSchedule::AfterSync` 系统可在同帧读取。
`On<GuiTransitionComplete>`、`On<GuiTransitionHook>` 和
`On<GuiTransitionCallback>` 可直接绑定到过渡所属控件；它们与对应 Message
同步发布，observer 不需要再按实体筛选消息。
`GuiTransitionHook` 使用 `entity` 与 `hook` 字段，`GuiTransitionCallback` 使用
`entity` 与 `callback` 字段，也在 Sync 后发布。demo 通过完成消息回收临时界面。

普通属性直接修改 ECS 组件：`GuiText`、`GuiIcon`、`GuiTransform`、`GuiDisplay`、
`GuiTextFormat`、`GuiName`、`GuiTooltips`、`GuiData`、`GuiButtonSelected`、`GuiSliderValue`、`GuiProgressValue` 以及滑动条、进度条、下拉框的完整状态。
将业务系统放在 `Update`，插件在推进动画前应用修改，并在本帧 Sync 更新 Bevy UI。

`GuiName::new("confirm")` 设置原生控件名称，可以挂在代码创建或包创建的根拥有者、窗口拥有者、
控件视图上；之后直接修改 `name.0` 或调用 `name.set(...)`。名称在首次创建时就生效，
`gui.name(entity)`、`child_by_name`、`find_by_name` 和 `child_by_path` 在布局快照刷新后使用新名称。
同名子控件按原生子节点顺序查找；名称可以为空，也不会改变包条目 ID 或资源地址。
移除组件保留当前原生名称，视图会重新投影该组件。视图上的 Bevy `Name` 同步原生名称，
空名称时显示控件种类；应用拥有者与装饰实体的 Bevy `Name` 独立，不用于原生查找。

`GuiTransform.skew` 使用 FairyGUI 的横、纵倾斜角，单位为度；与旋转、缩放和轴心一起作用于
控件、子控件和应用挂载的 Bevy UI 子节点。渲染、裁剪和指针命中使用投影后的同一矩阵。
可通过 `transform.skew = Vec2::new(15., -8.)` 修改，清零即可恢复；支持负缩放和零缩放。
`GuiSpace` 的坐标转换遵循原版 FairyGUI 到 Laya 的倾斜角符号转换。

`GuiPixelSnapping(true)` 开启原版像素对齐，也可通过 `GuiObjectMut::set_pixel_snapping`
即时修改，用 `gui.pixel_snapping(entity)` 查询。默认关闭；根或窗口拥有实体可声明初始值。
它在父容器局部逻辑坐标中，先扣除锚点再按 JavaScript `Math.round` 舍入位置，随后应用
轴心补偿和 DPI 缩放；负半整数向正方向取整，例如 `-0.5` 变成 `0`。
`GuiTransform.position`、尺寸、布局和关联保留原有小数，显示位置和 `GuiSpace` 同步更新，
单独切换对齐不会发布 `GuiXyChanged`。GUI 视图默认关闭 Bevy 的布局舍入，关闭此属性即可
恢复小数位置；它不保证经过父级旋转、缩放或非整数 DPI 后仍落在屏幕物理像素上。

按钮的 `GuiButtonSettings.related_controller` 按当前父对象的控制器名称绑定，
`related_page_id` 指定关联页面 ID；两者先于同帧的 `GuiButtonSelected` 写入生效。
更换或解除控制器会清空关联页面 ID，同帧明确修改的页面 ID 会随后应用。
移动按钮保留原控制器身份；原拥有者销毁后可设置新绑定。单独修改关联配置不会改变选择。

导出关联在构建结束时按原始子节点顺序绑定到目标对象，后续调整子节点顺序或排序优先级，
以及把关联对象或目标移到其他容器，都保留原目标身份。目标尺寸变化仍更新关联，
目标销毁后不会误绑占用原序号或存储槽位的新对象。父节点关联保留最初的尺寸订阅，
移动原父节点不会额外移动关联对象；换父节点本身也不会自动改绑。

所有控件的尺寸写入都会应用导出的最小／最大尺寸，并使用实际尺寸变化更新轴心、关联和布局。
通过 `GuiSizeConstraints { min: Vec2::new(80., 40.), max: Vec2::new(300., 0.) }`
可修改约束；`max` 中的零值表示该轴无上限。宽高使用未缩放的逻辑像素，缩放不受约束。
`GuiTransform.size` 投影夹取后的实际尺寸，运行时保留原请求尺寸，解除约束会重新应用该请求。
单独编辑 `GuiTransform.size.x` 或 `.y` 保留另一轴的请求值；即时接口提供 `set_width`、
`set_height` 和 `set_size_constraints`。可用 `gui.size_constraints(entity)` 查询当前约束。
非有限值、负约束和最大值小于最小值的约束轴会保留原配置，其余有效轴仍可更新。

容器、列表和树的内容边距可直接修改 `GuiMargin`，按左、上、右、下使用局部逻辑像素：

```rust,ignore
fn update_margin(mut margins: Query<&mut GuiMargin>) {
    for mut margin in &mut margins {
        margin.left = 12.;
        margin.right = 12.;
    }
}
// 创建根节点时也可以附加 GuiMargin::all(8.) 或 GuiMargin::new(12., 8., 12., 8.)。
```

修改边距会更新列表排版、滚动视口和软裁剪参数，控件外部尺寸保持不变。
与 FairyGUI 一致，Visible 溢出的容器保留原内容原点；列表之后的对齐偏移变化时才重新定位。
Hidden 溢出和滚动容器立即更新内容原点。普通滚动条仍贴合外部边缘，刷新头尾跟随视口原点。
允许有限负值；非有限字段恢复原值，其余有效字段继续生效。
查询使用 `gui.margin(entity)`，即时修改使用 `GuiObjectMut::set_margin`。

需要指定容器的内容区域尺寸时，可附加或修改 `GuiViewSize(Vec2::new(320., 180.))`，
插件会把当前边距及非浮动滚动条占用的空间加回外框。普通容器、列表和树共用此属性，
读取 `gui.view_size(entity)` 获取当前实际视口；即时接口为 `set_view_width`、
`set_view_height` 和 `set_view_size`。单独修改一个轴会保留另一个轴的原请求尺寸。
最小／最大尺寸约束仍作用于外框，投影值会反映约束后的视口；普通容器的视口可以为负，
滚动视口最小为一个逻辑像素。非有限字段单独忽略。同一轮同时明确修改 `GuiTransform.size`
与视口尺寸时，外框尺寸在其修改的轴上优先。边距以后发生变化不会自动重放旧视口请求。

硬裁剪使用原版容器和遮罩的作用范围，并投影为 Bevy 的 `CalculatedClip`，渲染和输入共享裁剪区域。
Hidden 容器抵消左、上边距造成的内容平移，裁剪宽高按 Laya `updateMask` 只扣右、下边距；
滚动容器按视口和边距裁剪内容、刷新头尾，普通滚动条保留在遮罩外。
关闭裁剪、允许内容进入边距和按需滚动条回收空间均沿用包内配置。
外部 Bevy 容器的裁剪及应用子节点的 overflow、`OverrideClip`、`FixedNode` 继续参与裁剪栈。

组件、列表和树中导出的 `clipSoftness` 会保留并渲染为边缘渐隐，也可通过
`GuiClipSoftness(Vec2::new(24., 20.))` 修改，宽度单位为控件局部逻辑像素，零值关闭。
该效果遵循 FairyGUI 标准运行时的软裁剪规则；Laya 参考运行时会跳过这组导出数据。
隐藏溢出的组件会软化四边；滚动容器仅在仍有内容的方向渐隐。
`GuiScrollSettings.softness_on_top_left` 默认 `false`，启用后，离开起点时左／上边缘也渐隐。
渐隐不改变控件尺寸和输入命中范围，容器自身图形、滚动条及刷新头尾保持原有外观；
父级透明度、混合模式和重叠控件分别参与正常合成。Visible 溢出及禁止裁剪的滚动容器忽略该效果。
宽度必须有限且非负，无效写入会恢复原值。即时修改可调用 `GuiObjectMut::set_clip_softness`。

运行时关联直接用 ECS 实体和 `RelationType` 建立，无须使用核心对象编号：

```rust,ignore
fn bind_layout(gui: &mut GuiMut, owner: Entity, target: Entity) {
    gui.add_relation(owner, target, RelationType::CenterCenter, false);
    gui.add_relation(owner, target, RelationType::Size, false);
}
```

关联保留建立时的相对偏移；目标可以是控件视图、根拥有实体或窗口拥有实体。
`percent` 为真时按目标尺寸比例变化，重复添加同一种关联保留原有比例策略；
需要更改策略时先 `remove_relation` 再添加。`has_relation` 查询指定类型；
`remove_relation` 移除指定类型，`Size` 同时展开为宽、高；`clear_relations_to` 清空某个目标，
`clear_relations` 清空对象上的全部关联，包括资源导出的关联。
增删和清空操作立即更新模型，放入 `Update` 后在本帧同步投影；返回值表示是否改变了定义。
尚未加载完成、无效实体或自身目标的添加返回 `false`，不会排队重试。
独占系统可使用 `World::gui_add_relation`、`gui_remove_relation`、`gui_has_relation`、
`gui_clear_relations_to`，或 `world.gui_mut(owner).unwrap().clear_relations()`。
目标重排或换父节点后保留原对象身份，销毁后不会跟随复用其位置的新对象。
扩展边关联保留尺寸限制前的请求值，恢复空间后继续按该值计算；
父组件关联子对象宽高／右下扩展边时，使用导出的设计尺寸与子对象初始尺寸，
不会把临时修改的父组件尺寸累计进关联偏移。
`--smoke-relation-api` 验证动态增删、根／视图别名、渲染位置和目标销毁。

组合通过 `GuiGroupLayout` 修改横向／纵向排列、间距、隐藏成员排除和固定尺寸策略；
成员仍是同一父容器下的兄弟实体。横向排列保留成员的纵向位置，纵向排列保留横向位置，
因此编辑器保存的左／居中／右对齐和关联不会被抹掉。组合移动会同步移动成员。
组合及成员的尺寸关联按原版顺序处理轴心与对齐补偿，父容器缩放时不会重复平移；
锚点轴心的成员保持关联边缘，组合边界也会同步更新。
通过 `GuiTransform.position` 只修改一个坐标轴时，另一个轴保留关联更新后的当前位置；
同一帧修改尺寸与位置时，也会保留未编辑轴的居中／右对齐补偿。
重复设置相同的组合归属不会重置成员的原始尺寸比例，避免再次缩放时累积取整偏移。
设置横向或纵向排列后，修改 `GuiTransform.size` 会按原比例调整成员，并应用成员的尺寸上下限；
`auto_size_disabled = true` 时，内容变化后继续使用组合的固定尺寸分配空间。
`main_grid_index` 是所有成员中的序号（包含被排除的隐藏成员），默认 `None`；
指定后，空间充足且不受尺寸上限限制时，主格子吸收额外空间，其余成员保持尺寸。
`main_grid_min_size` 默认 50，空间不足时按比例分配。反复缩放保留原比例，避免累计取整偏移。
可通过 `gui.group_layout(entity)` 查询配置，或通过 `GuiObjectMut::set_group_layout` 即时修改。
`gui.group(member)` 查询所属组合，`gui.group_members(group)` 按兄弟节点顺序遍历直接成员，
包含隐藏成员；嵌套组合不会被展开。`gui.get(member).unwrap().group()` 也能读取所属组合。
运行期通过 `GuiMut::set_group(member, Some(group))` 加入或切换组合，通过 `None` 退出；
独占系统可调用 `world.gui_set_group(member, Some(group))`。接口返回归属是否发生变化，
拒绝未就绪实体、非组合目标、跨父容器目标及循环归属。成员仍是原父容器的子节点，
在 `Update` 中调用后，本帧同步会更新对齐、边界、可见性及查询快照。

```rust,ignore
fn configure_group(mut groups: Query<&mut GuiGroupLayout>, target: Entity) {
    if let Ok(mut layout) = groups.get_mut(target) {
        layout.layout = GroupLayoutType::Horizontal;
        layout.column_gap = 8;
        layout.auto_size_disabled = true;
        layout.exclude_invisibles = true;
        layout.main_grid_index = Some(1);
    }
}
```

列表和树的 `GuiListLayout` 可直接修改布局类型、行列数、间距、对齐与自动拉伸。
修改会重新布局普通列表及虚拟列表，并同步滚动内容范围；不合法的计数或虚拟几何会保留
原布局。对齐量作用在列表内容容器上，行项目坐标仍保持原生局部坐标。
`GuiListSettings` 控制点击列表项时滚入视口，以及不可见行是否折叠布局；折叠只改变位置和内容范围，
不改变项目顺序、索引或选择状态。
它的 `selection_mode` 可直接设置 `ListSelectionMode::{Single, Multiple, MultipleSingleClick, None}`，
`selection_controller` 可绑定列表父对象上的控制器名称，`None` 解除绑定；不存在的名称会保留原绑定。
切换模式或绑定控制器本身不改变已有选择，后续选择按新配置执行。与 `GuiListSelection` 同帧修改时，
配置先于选择生效。
绑定按设置时的父对象解析，列表换父节点后保留原控制器身份；修改其他配置不会误绑新父节点的
同名控制器。原控制器随拥有者销毁后解除有效关联，可再通过 `selection_controller` 设置新绑定。
直接修改行的 `GuiDisplay.visible`、`GuiTransform.size` 或列表自身尺寸，也会在当帧
刷新普通列表和树的布局、自动行宽与滚动内容范围，无需再调用布局方法。

```rust,ignore
fn update_label(mut labels: Query<&mut GuiText>, target: Entity) {
    if let Ok(mut text) = labels.get_mut(target) {
        text.set("Hello");
    }
}

fn move_button(mut transforms: Query<&mut GuiTransform>, target: Entity) {
    if let Ok(mut transform) = transforms.get_mut(target) {
        transform.position = Vec2::new(20., 30.);
    }
}
```

这些属性保留上次模型值，只写入业务实际修改的字段，输入、关联、控制器和动画的结果
会同步回组件。未变化时保留组件变更标记。修改控件的视图实体；根创建前的位置、尺寸
用 `GuiView` 的构造方法设置，其余初始属性可随拥有者一起挂载，资产就绪后应用。
移除属性组件会恢复原生投影；移除拥有者会一起清理对应状态。

FairyGUI 编辑器导出的多语言 XML 可直接配置到 `GuiConfig.translations`：

```rust,ignore
let source = std::fs::read_to_string("locales/zh-CN.xml")?;
app.insert_resource(GuiConfig {
    translations: TranslationTable::from_xml(&source)?,
    ..default()
});
```

使用编辑器导出的 `<resources><string name="包ID组件ID-控件ID">译文</string></resources>`
格式，不需要把原文改成占位符。例如 Basics 的 Demo_Text 中，`9leh0eyfnz0z1z-n0`
对应 `n0` 的文字。XML 的实体与 CDATA 会解码，重复键取最后一项，未提供的键保留原文。
支持普通/富文本、输入提示、工具提示、按钮标题和选中标题、标签标题、下拉选项、
列表/树的条目标题和子控件文字覆盖，以及文本齿轮的页面值和默认值。

译文在组件构建时应用，先于控制器初始化、文字测量和首帧视图创建。嵌套组件按各自的
包和资源 ID 查找，分帧构建会保留启动时的语言快照。修改翻译表影响之后构建的界面，
已有界面和用户输入保持原值；需要切换已有界面的语言时重新创建相应根。
共享 `.fui` 资产不被修改，也不会因另一个实例使用不同语言而被污染。
`TranslationTable::set` 可按相同键规则直接登记文案。
`--smoke-translations` 验证分帧创建、中文与英文渲染、富文本、输入提示及实例间语言隔离。

文本模板变量通过 `GuiTextVars` 直接编辑，按钮、标签和下拉框转发到实际标题字段：

```rust,ignore
commands.entity(title).insert(GuiTextVars::new([
    ("name", "Alice"),
    ("score", "100"),
]));
// GuiText 可保存 "Hello {name=Guest}, score: {score}"。
fn update_score(mut texts: Query<&mut GuiTextVars>) {
    for mut vars in &mut texts {
        vars.set("score", "200");
    }
}
```

支持 `{name}`、`{name=默认值}`、`\{` 转义和 Unicode；缺失变量替换为空，已设置的空值
不会回退到默认值，变量值只展开一次。FUI 的模板开关创建空变量表，`clear()` 保持
模板展开并清空变量，`disable()` 恢复原样文字。`GuiText` 和文本齿轮保留源模板，
变量在翻译之后、UBB／HTML 和密码遮罩之前展开，并参与普通／位图字体自动尺寸测量。
`GuiQuery::text_variables` 查询当前配置，`GuiObjectMut::set_text_variables` 可立即修改；
同帧修改不同变量会保留未编辑键的原生更新。拥有者组件可等待资产并随模板替换应用。
输入框保留源模板，编辑器显示展开结果；用户编辑后以实际输入替换源文本，提示文字不展开。
`--smoke-text-vars` 验证导出默认值、运行期变量、富文本、输入框、嵌套标题及尺寸更新。

富文本的链接样式和空白处理可逐控件配置，普通字体、位图字体及 UBB 转换共用设置：

```rust,ignore
commands.entity(title).insert(GuiHtmlOptions {
    link_color: Some("#FF8800".into()),
    link_underline: false,
    ignore_whitespace: true,
});
```

修改 `Query<&mut GuiHtmlOptions>` 会在本帧重新解析并测量；也支持根/窗口拥有者及
按钮、标签、下拉框的标题转发。`GuiQuery::html_options` 查询当前设置，
`GuiObjectMut::set_html_options` 立即写入运行时。显式文字颜色优先于链接默认颜色，
关闭链接下划线仍保留字段下划线和 `<u>`。颜色使用原生字符串语法，`None` 继承文字色；
空白处理遵循原版 HTML 解析器的分段修剪规则。纯文本不受影响，关闭富文本后保留设置。
`--smoke-html-options` 验证独立配置、HTML/UBB 样式、运行时恢复默认及实体复用。

普通字体的 `auto_size = 3` 会在绘制前按实际段落测量缩小字号，支持单行宽度适配及
多行高度搜索；富文本的独立字号和行距一起缩小，内联图片保持自己的尺寸。
源文本、`GuiTextFormat.font_size` 和控件外框保持原值；改大外框或缩短文字后自动恢复。
字体迟到、DPI 和样式变化会重新计算。`--smoke-raster-shrink` 验证真实窗口中的适配与恢复。

`auto_size = 4` 对普通字体应用省略号：单行只保留第一行，多行按高度保留可见行，
保持富文本样式和链接身份。末尾图片可替换为继承前文样式的 `…`，被截掉的图片和链接
不再参与绘制与命中。源文本、编辑缓冲和字号保持原值，放大外框会恢复内容；输入框
获得焦点后使用完整编辑视图。提示文字也走同一显示投影。
截断遵循原版的 10 像素预留和 UTF-16 字符删减规则，极窄外框仍可能放不下省略号。
`--smoke-raster-ellipsis` 验证截断、恢复和输入框焦点切换。

文字样式直接修改 `GuiTextFormat`，按钮、标签和下拉框会转发到其标题文字：

```rust,ignore
fn style_text(mut formats: Query<&mut GuiTextFormat>, target: Entity) {
    if let Ok(mut format) = formats.get_mut(target) {
        format.font_size = 32;
        format.color = Color::srgb(0.2, 0.6, 1.0);
        format.bold = true;
        format.stroke = 2.0;
        format.stroke_color = Color::BLACK;
    }
}
```

组件同时提供字体、水平/垂直对齐、行距、字距、粗体/斜体/下划线、单行、自动尺寸、
UBB 和 HTML 开关。`font = None` 使用默认字体，也支持系统字体族、外部字体资产和
`ui://` 位图字体；显式字体 URL 使用已注册的包副本，普通/富文本、输入提示与文本测量
保持同一来源，所选资源缺失时不会改用其他副本。
颜色接受 Bevy `Color`，转换到 sRGB 后写入模型。灰态等显示效果
不改变这里的原始颜色，文本内容仍通过 `GuiText` 修改。未编辑的样式字段跟随原生
控制器和过渡变化；颜色按原版回写当前页的颜色齿轮，字号修改不回写字号齿轮。
格式变化在同帧文本测量之前生效，自动尺寸继续参与关联与列表布局。

`GuiQuery::text_format` 可读取根拥有者或控件的格式。初始格式可随根拥有者挂载，
其所有字段都会作为初始配置；仅修改导出格式的少数字段时，在 Initialize 查询并编辑。
即时操作可用 `GuiObjectMut::text_format` / `set_text_format`。无文字标题的控件不带
该组件。`--smoke-text-format` 验证格式修改、普通/富文本/位图输入切换和真实按钮点击。

图形绘制可通过 `GuiGraph` 修改，位置与尺寸继续使用 `GuiTransform`：

```rust,ignore
fn configure_graph(mut graphs: Query<&mut GuiGraph>, target: Entity) {
    if let Ok(mut graph) = graphs.get_mut(target) {
        graph.kind = GraphType::RegularPolygon;
        graph.sides = 5;
        graph.start_angle = -90.;
        graph.distances = vec![1., 0.5, 1.2];
        graph.fill_color = Color::srgb(0.2, 0.7, 1.);
        graph.line_size = 3;
        graph.line_color = Color::BLACK;
    }
}
```

支持 Empty、Rect、Ellipse、Polygon 和 RegularPolygon；按原版，Ellipse 实际是以宽度
一半为半径、位于 `(width/2, height/2)` 的圆，绘制和命中可以超出声明矩形。任意多边形
使用 `polygon_points: Vec<Vec2>`，缩放尺寸不改写这些局部坐标；正多边形使用较小尺寸
生成顶点，缺少或为 NaN 的距离系数取 1。未修改字段跟随原生变化。

`corner_radius` 顺序为左上、右上、左下、右下；`None` 使用普通矩形命中，提供圆角数组
时沿用原版 DrawPath 不参与 HitArea 的行为。命中不取决于填充或描边透明度。
Empty 不绘制也不命中。非有限坐标、角度、圆角或无限距离会恢复上次有效字段，其他
修改仍可生效。有效 NaN 距离保留，不会造成逐帧组件改写或几何重建。

`GuiColor` 也可改填充色，并按原版回写颜色齿轮；`GuiGraph.fill_color` 使用绘制参数
路径，不回写图形自身的颜色齿轮。同帧同时修改两者时 `GuiGraph` 的显式填充色优先。
非零半透明填充按原版写入对象的 `GuiDisplay.alpha`，填充绘制时使用不透明颜色，
描边一起受该对象透明度影响，声明的填充色仍保留 alpha。之后手动修改透明度或播放
透明度动画可正常生效；再次改变图形样式或尺寸会重新应用填充 alpha，并更新当前
外观齿轮页。全透明／不透明填充保留对象原来的 alpha；零尺寸图形在恢复尺寸后应用。
可用 `GuiQuery::graph` 查询配置，或用 `GuiObjectMut::set_graph` 即时修改。
矩形和圆通过独立的绘制子节点显示；描边不参与控件的布局尺寸，也不会偏移应用
挂载的子节点。任一轴为零时不绘制，恢复尺寸后重用控件视图并重新生成绘制节点。
尺寸小于描边厚度时，额外绘制区域保持以控件中心展开，布局边界保持声明尺寸。
普通矩形按原版顺序绘制内缩填充和上／下／左／右四条描边，透明描边也保留填充内缩；
窄矩形保留原版带符号的绘制尺寸，重叠描边逐次混合透明度。绘制使用同一 UI 材质，
命中仍采用声明矩形；全透明矩形保留命中能力。
圆按原版 `DrawCircleCmd` 内缩半个线宽（包括透明线色），由 `GraphicsRunner.arc`
生成路径并复用原版描边网格。路径细分随父级变换、窗口 DPI 和 UiScale 更新，
更新时保留绘制实体与材质。线宽等于直径时路径退化；超过直径时保留带符号半径，
命中仍采用原版未内缩的圆。
圆角矩形按原版 `DrawPath` 的 `lineTo`／`arcTo` 生成路径，填充使用 Earcut 三角剖分，
描边以路径为中心向内外展开。保留大圆角、负圆角和原版的小段过滤规则，不自动压缩
圆角；透明描边不内缩填充。提供全零圆角数组仍使用 DrawPath，沿用原版不命中的策略。
所有图形都通过独立的 UI 材质子节点绘制，形状切换时重用实体、材质与缓冲区。
多边形和正多边形按 `DrawPolyCmd` 应用半像素对齐、闭合路径后，再按原版规则填充：
三角形与圆使用三角扇，其余路径使用 Earcut。自交轮廓的绘制与命中可能不同，命中
仍沿用原版 HitArea 的未偏移轮廓。填充和描边按三角形顺序叠加透明度，共享边只覆盖
一次，保留重复轮廓与超粗描边的重叠效果。窗口验证会读取 GPU 截图像素检查透明度。
`--smoke-graph-properties` 验证形状切换、原版圆的外扩绘制/命中、轮廓穿透和回收。

按钮配置通过 `GuiButtonSettings` 修改：

```rust,ignore
fn configure_button(mut buttons: Query<&mut GuiButtonSettings>, target: Entity) {
    if let Ok(mut button) = buttons.get_mut(target) {
        button.mode = ButtonMode::Check;
        button.change_state_on_click = true;
        button.selected_title = Some("已选中".into());
        button.selected_icon = Some("ui://MyPackage/selectedIcon".into());
        button.down_effect = 2;
        button.down_effect_value = 0.8;
    }
}
```

`ButtonMode` 提供 Common、Check、Radio。选中值使用 `GuiButtonSelected`，基础标题和
图标使用 `GuiText` / `GuiIcon`；选中标题/图标不覆盖基础值或按钮自身的文字/图标齿轮。
清空选中标题或图标会立即恢复基础值，基础图标也为空时清除已有图标。
切回 Common 会先按旧模式取消选择，因此 Check 按钮可能联动关联控制器的相反页；
程序配置和选中赋值不投递 `StateChanged`。

FUI 按钮实例的标题、选中标题、图标、颜色和字号会按原版顺序应用，颜色与字号
支持转发到嵌套 Label／Button 的实际文本字段。null 字段保留模板值，空字符串显式
清空；Common 按钮忽略导出的选中标记。构建时的选中显示不会提前切换父控制器或
调整兄弟顺序；有关联控制器时，最终选中值由父控制器的初始页决定。之后的 ECS
编辑继续生效。

`sound` 为 `None` 或空字符串时关闭点击音效，`sound_volume_scale` 保留有限原始值，
播放时沿用音频适配层的 0..=1 裁剪。`change_state_on_click = false` 保留点击事件和音效。
`down_effect` 为 0 关闭、1 压暗非文本子控件、2 绕中心缩放；缩放强度必须为有限正数。
按住期间更改效果会先撤销旧效果，再应用新效果，松开后恢复基础尺度；无效效果配置
恢复上次有效值，其余字段仍可更新。配置在本帧输入之前按完整属性顺序同步。
`GuiQuery::button_settings` 可查询根拥有者或按钮视图，直接编辑可用 `set_button_settings`。
`--smoke-button-properties` 验证真实点击、选中显示、模式切换、按住时的动态缩放、
导出实例的嵌套标题样式、初始控制器页面、运行期修改和回收。

输入框的编辑属性通过 `GuiTextInputSettings` 修改：

```rust,ignore
fn configure_input(mut inputs: Query<&mut GuiTextInputSettings>, target: Entity) {
    if let Ok(mut input) = inputs.get_mut(target) {
        input.editable = true;
        input.password = true;
        input.max_length = 6;
        input.prompt_text = Some("请输入密码".into());
        input.prompt_color = Color::srgb(0.4, 0.6, 0.8);
        input.try_set_restrict(Some("0-9")).expect("valid character class");
    }
}
```

控件标题为输入框时也会转发这些属性，可用 `GuiQuery::input_settings` 查询。
单行/多行通过 `GuiTextFormat.single_line` 设置；密码输入按原版使用单行编辑。
`editable = false` 保留焦点、选择和复制，并阻止排队中的用户修改；程序通过
`GuiText` 赋值继续生效。字符限制和 UTF-16 长度预算只约束用户输入、粘贴和 IME 提交，
改变限制不截断已有值。密码遮罩保留真实编辑值，`GuiText` 始终提供真实提交值。

提示文字按原版 UBB 移除模式处理，使用独立的 `prompt_color`，不进入模型文本或
编辑缓冲。`try_set_restrict` 在修改组件前验证表达式并返回错误；直接写入非法
`restrict` 时记录告警并恢复上次有效规则，其余字段仍会应用。未编辑的字段跟随
原生变化，切换密码和只读状态保留输入实体。即时操作可用 `set_input_settings`。
`--smoke-input-properties` 验证提示、真实键盘/IME、密码、只读和程序赋值。

图片和 Loader 的常用属性也可直接修改：

```rust,ignore
fn configure_loader(
    mut loaders: Query<&mut GuiLoaderSettings>,
    mut fills: Query<&mut GuiImageFill>,
    mut colors: Query<&mut GuiColor>,
    target: Entity,
) {
    if let Ok(mut loader) = loaders.get_mut(target) {
        loader.fill = 1; // fit
        loader.align = 1;
        loader.vertical_align = 1;
        loader.shrink_only = true;
    }
    if let Ok(mut fill) = fills.get_mut(target) {
        fill.method = FillMethod::Radial360;
        fill.amount = 0.75;
    }
    if let Ok(mut color) = colors.get_mut(target) {
        color.0 = Color::srgb(0.4, 0.8, 1.0);
    }
}
```

`GuiLoaderSettings` 提供六种内容缩放、水平/垂直对齐、只缩小、自动尺寸、组件
`use_resize` 和后续失败时的错误图标开关。资源地址通过 `GuiIcon` 修改，加载结果
通过 `GuiLoaderState` 读取。改设置会保留已装载组件及其实体，自动尺寸结果同步回
`GuiTransform`；`use_resize` 让组件内容使用其自身关联调整尺寸。
外部图片地址按传入的 Bevy 资产路径加载，例如 `images/avatar.png` 或
`shared://images/avatar.png`，不会自动添加 `.fui` 所在目录；外部图片的资源解析不依赖所属包。
包内图片继续使用 `ui://` 地址。错误的资产路径通过 `GuiLoaderState::Failed` 报告。
同一包 ID 从不同路径加载时，Loader 的图片、影片、组件和错误标记统一使用
运行时先登记的包资产；包 ID URL 与包名 URL 的解析一致。已登记资产暂时缺失时
报告缺失，恢复该资产后可继续加载，不会借用另一个目录中的副本。
`--smoke-package-assets` 验证重复包的资源目录、实际渲染、状态和销毁，
也覆盖普通/富文本及输入提示的位图字体来源，以及两种富文本后端的内联图片和影片。
自动尺寸受最小／最大尺寸限制时，内容会使用限制后的实际尺寸继续计算填充和
左／居中／右对齐。图片与影片在完整画布对齐后再应用裁切偏移；组合边界及关联
跟随实际尺寸更新。`--smoke-group-alignment` 覆盖组合中的受限自动装载器对齐。
装载器的图片／影片尺寸会先统一更新，再完成关联、组合和列表布局，最后计算内容
显示矩形；较晚更新的成员不会让已遍历内容滞后一帧。该窗口检查也覆盖关联装载器
切换资源时的每帧内容尺寸。

`GuiImageFill` 用于 Image 和 Loader 图片/影片的填充遮罩。`amount` 保留 `f64`
精度及原始值，绘制时限制在 0..=1；修改遮罩保留对象的布局和输入矩形。
未编辑的字段会跟随进度条等原生更新。Loader 装载的组件通过自身属性控制外观，
Loader 的颜色和图片遮罩作用于其图片/影片通道。

`GuiColor` 提供图片、影片、Loader 的着色、图形填充色以及文字/控件标题颜色，
使用 Bevy `Color` 并转换到 sRGB。它与 `GuiTextFormat.color` 同步；同帧显式修改
二者时以 `GuiTextFormat.color` 为准。灰态、滤镜与祖先透明度继续参与最终绘制，
组件中保留原始颜色。`GuiQuery::color`、`image_fill`、`loader_settings` 可读取这些
属性，`GuiObjectMut` 也提供对应即时 setter。无对应属性的对象不会挂载该组件。
`--smoke-visual-properties` 验证 Loader 布局、颜色、遮罩、资源切换及实体保留。

图片翻转通过 `GuiImageFlip` 设置，仅用于 GImage：

```rust,ignore
if let Ok(mut flip) = flips.get_mut(image) { // Query<&mut GuiImageFlip>
    flip.0 = FlipType::Horizontal;
}
```

支持 None、Horizontal、Vertical、Both。它按原版修改对象缩放，而非翻转纹理 UV；
填充遮罩及挂在图片上的子节点也参与反射。改变翻转值会把缩放重置为对应的 ±1，
并捕获 Size 齿轮；重复设置同一值保留自定义缩放。同帧显式修改 `GuiTransform.scale`
时以该缩放为准。`GuiTransform` 仍保存逻辑位置/尺寸，`GuiSpace` 使用实际显示变换。
按原版，无轴心图片改尺寸或缩放后可能保留旧显示补偿，下一次位置变化才刷新；
重新赋同一翻转值不会刷新补偿。设置为 None 会取消翻转并重置缩放。

导出的图片翻转同样遵循这条链路，非零翻转会覆盖之前读取的缩放；MovieClip 的
导出翻转字节仍按原版忽略，Loader 没有该属性。
可用 `GuiQuery::image_flip` 查询，或调用 `GuiObjectMut::set_image_flip` 即时设置。
核心回归数据执行未修改的 GImage/GObject 方法，覆盖 87 个状态及 261 个坐标点，
使用标量 Sprite 矩阵宿主，不代表原版 GPU 像素一致性。
`--smoke-image-flip` 检查四种翻转、重复赋值、尺寸/位置补偿、轴心/旋转、填充、
置灰与透明度，保留视图/子节点，并捕获 48 个 GPU 采样点。

混合模式和颜色滤镜也可直接修改组件：

```rust,ignore
fn configure_effects(
    mut blends: Query<&mut GuiBlendMode>,
    mut filters: Query<&mut GuiColorFilter>,
    target: Entity,
) {
    blends.get_mut(target).unwrap().0 = Some(BlendMode::Multiply);
    filters.get_mut(target).unwrap().0 = Some(ColorFilterParams {
        saturation: -0.5,
        hue: 0.25,
        ..default()
    });
}
```

`GuiBlendMode(None)` 恢复父级继承，`Some(BlendMode::Normal)` 显式使用普通混合；
这和枚举值 `BlendMode::None` 不同，后者仍是一个显式模式。
`GuiColorFilter(None)` 移除本地滤镜，`Some(default())` 保留单位滤镜及其离屏隔离。
修改已有滤镜的单个通道会保留原生动画对其他通道的修改。参数使用原版 -1..1 单位，
矩阵计算会夹紧超出范围的值，将 NaN 按 0 处理；组件保留原值且不会因 NaN 逐帧改写。
置灰期间保留本地滤镜，恢复后显示最新配置；组件容器沿用原生置灰控制器/子控件行为。

可用 `GuiQuery::blend_mode` / `color_filter` 查询，或用 `GuiObjectMut::set_blend_mode`
/ `set_color_filter` 即时修改。`--smoke-compositor` 使用这些组件验证实际混合、滤镜、
嵌套隔离与动态更新。具体模式和渲染限制见[离屏合成](docs/compositing.md)。

组件遮罩可通过实体直接绑定，无需访问内部对象编号：

```rust,ignore
commands.entity(panel).insert(GuiMask::new(mask_shape));
commands.entity(panel).insert(GuiMask::reversed(mask_shape));
commands.entity(panel).insert(GuiMask::default()); // 清除遮罩
// 已成功绑定的声明被移除时，也会清除它管理的遮罩。
commands.entity(panel).remove::<GuiMask>();
```

`panel` 与 `mask_shape` 支持控件视图、根拥有者和窗口拥有者。资源尚未就绪时保留
当前遮罩，加载后自动绑定；拥有者切换模板后重新解析，自身或祖先等非法来源不会
修改现有遮罩。视图上的声明优先于拥有者上的声明。未变更的声明不会重复调用
原生 setter，也不会覆盖后续的即时修改。

`GuiQuery::mask` 或视图上的只读 `GuiMaskState` 提供实际遮罩源的视图实体及反向标记，
包括 `.fui` 自带的遮罩。`assigned` 区分未设置和来源已销毁的遮罩，后者的 `source`
为 `None`，原生身份仍被保留，避免内容突然失去遮挡。快照不会自动创建声明。即时修改使用
`GuiMut::set_mask(panel, Some(mask_shape), reversed)`，独占系统可使用
`World::gui_set_mask`；这些方法在来源未就绪时返回 `false`，不排队重试。
来源销毁不会误绑定到新建对象；显式清除或移除已成功绑定的声明可释放遮罩。
`--smoke-masks` 通过 ECS 声明验证真实窗口中的普通/反向遮罩、替换、清除及输入命中。

组件空白区域是否参与命中，通过 `GuiOpaque` 修改：

```rust,ignore
if let Ok(mut opaque) = components.get_mut(panel) { // Query<&mut GuiOpaque>
    opaque.0 = false;
}
```

`true` 让组件矩形参与命中，`false` 让没有子控件的空白位置穿透；子控件仍可接收事件
并向该组件冒泡。它独立于 `GuiDisplay.alpha` 和 `touchable`，不会改变绘制不透明度，
也不会禁用整棵子树。透明父容器仍可作为拖动/滚动的祖先。可在等待资源的根拥有者上
挂载初始值，使用 `GuiQuery::opaque` 查询，或调用 `GuiObjectMut::set_opaque` 即时修改。

像素、子控件和遮罩命中区域遵循原生优先级，修改 opaque 不会替换自定义区域。
遮罩设置会改变内部 mouseThrough/hitTestPrior；清除遮罩保留这些副作用，重复赋相同
opaque 不会重置它们。显式切换 opaque 可重新打开穿透，届时遮罩区域仍限制组件自身
的命中，但不再作为子控件的提前命中门。普通组件的鼠标/触摸均使用这条策略。
核心对照执行原版 GComponent 和 InputManager 方法，覆盖 24 个状态与 120 个命中点。
`--smoke-opaque` 验证真实窗口中的空白穿透、组件切换、子事件冒泡、alpha 为零时的
命中、touchable/visible、旋转/改尺寸、按下期间切换及实体回收。

播放、补间、滚动和树展开等操作通过 `GuiMut` 直接调用，不经过对象消息队列：

```rust,ignore
fn play(mut gui: GuiMut, target: Entity) {
    if let Some(mut object) = gui.get_mut(target) {
        object.play_transition("t0", 1);
        object.scroll_to(Vec2::new(0., 200.), true);
    }
}
```

`get_mut` 接受控件视图、根拥有者或窗口拥有者；对象尚未创建或已销毁时返回 `None`。
操作立即修改模型，渲染及只读查询在插件同步后刷新。初始播放放在 `GuiSchedule::Initialize`；
该阶段已完成对象创建。独占系统和测试可用 `World::gui_mut`，使用方式相同。
拥有者移除配置、换模板或销毁后，直接编辑、关联和拖放服务立即拒绝该别名，
不会修改同步前仍保留的旧界面；新模板就绪后可继续用同一拥有者实体访问。
可写属性组件也只同步到当前模板；拥有者换模板或等待新资源期间保留应用写入，
新对象创建后再应用，避免文字、外观和几何更新提前影响旧视图。
移除根／窗口配置会立即使拥有者别名失效，随后插回完全相同的配置也不会恢复旧绑定。
直接服务等待新实例，可写属性与按钮弹层引用在新实例创建后继续生效。
`GuiMut`、`GuiDrag`、`GuiInput` 都会读取根／窗口配置；同一系统若还需要
`Query<&mut GuiView>` 或 `Query<&mut FairyGuiWindow>`，通过 `ParamSet` 分开借用。

通过 `object.tween_with_options(target, GuiTweenOptions { .. })` 可设置延迟、缓动、
重复次数、往返、取整和时间倍率；负数重复次数表示无限循环，正数表示额外重复次数。
默认缓动为 QuadOut，未知缓动编号也按原版回退到 QuadOut。
`ease_overshoot_or_amplitude` 控制 Back 超调量或 Elastic 振幅，默认 `1.70158`；
`ease_period` 为 Elastic 周期（秒），默认 `0` 自动取时长的 `0.3` 倍，
ElasticInOut 取 `0.45` 倍。Elastic 振幅小于 `1` 时按 `1` 计算，
这些参数不影响其他缓动。非有限参数返回 false 并保留当前播放。
`GuiTweenTarget::Progress(value)` 修改进度条的原始数值，显示比例
仍按范围裁剪；通用补间使用 f32 数值。无效参数返回 false，并保留当前补间。
`GuiProgressState::is_tweening()` 同时反映通用进度值补间和进度条自身的数值补间。
Cooldown 演示使用生成绑定和两条独立的原生循环补间（0→100 用 5 秒，10→0 用 10 秒），
界面销毁时自动回收；`--smoke-cooldown` 验证缓动、循环、图标和销毁。

通用补间可以通过 `gui.tween(entity, property)` 或只读 `GuiTweens` 查询当前样本、
经过时间、时长、延迟、缓动编号及参数、暂停状态和时间倍率。`gui.tween_mut(entity, property)` 与
`object.tween_mut(property)` 返回直接编辑器，提供 `set_paused`、`set_time_scale`、
`seek`、`finish`、`set_breakpoint` 和 `stop`，根／窗口拥有者与实际视图实体均可使用。
运行中还可直接调用 `set_duration`、`set_delay`、`set_ease`、
`set_ease_overshoot_or_amplitude`、`set_ease_period`、`set_repeat(repeat, yoyo)`
和 `set_snapping`。取整遵循原版 `Math.round`：半整数向正方向取整，
例如 `-10.5 → -10`，数值补间和路径均采用同一规则。
这些修改保留起止值、已播放时间、暂停和完成状态，
下一次推进或 `seek` 才按新配置采样，不会重建补间或立即改变当前显示。
`GuiTweenState::snapping()` 可查询取整配置。时长和延迟必须是非负有限数，
缓动参数必须是有限数；无效值返回 false 并保留配置。
已通过 `seek` 结束的补间修改配置后仍保持结束状态；需要再次 `seek` 才重新采样。
`seek` 时间包含初始延迟，已开始的补间回跳到延迟前时停在起点；暂停或零倍率不自动恢复。
`finish` 按重复/往返配置应用原版结束样本并发布一次 `GuiTweenComplete`；
未设置截断的无限循环采用原版两轮处的样本，`stop` 保留当前值且不发布完成通知。
快照在输入派发前和 Sync 刷新，无活动补间时移除组件，未变化的快照保持变更标记。

`object.tween(target, duration, ease)` 从调用时的当前值启动通用
补间。`GuiTweenTarget` 支持位置、尺寸、缩放、透明度、旋转、进度值、颜色、路径和抖动；`ease` 使用 FairyGUI
缓动编号（5 为默认 QuadOut）。相同对象与属性的新补间会替换旧补间，不同属性可
同时运行；`stop_tween(GuiTweenProperty)` 停在当前值。零时长立即落到终值，非法
尺寸、非有限值或负时长丢弃；调用前须等待目标对象就绪。
补间自然结束后在控件视图实体上触发 `GuiTweenComplete`，可通过
`commands.entity(view).observe(...)` 接收；通知发生在 Sync 的最终几何快照刷新后。
停止、替换与销毁会取消尚未发布的完成通知，零时长也只通知一次。

`GuiTweenOptions::breakpoint: Option<f32>` 在指定播放时间截断，时间不包含初始延迟，
包含重复轮次；默认 `None`。`set_breakpoint(Some(seconds))` 可运行中设置，
`set_breakpoint(None)` 取消截断，下一次推进或跳转时生效。负值和非有限值被拒绝。
截断先于重复／往返计算，因此可停在反向行程中的任意位置；抖动被截断时恢复起点。
`finish` 同样使用截断时间。`GuiTweenState` 可查询 `breakpoint()`、
`is_completed()` 与 `all_completed()`；暂停跳转到截断点会先更新最终样本，
恢复非零推进后才发布完成事件。取消截断本身不会重置已结束状态，可再次 `seek` 恢复。
`GuiTweenComplete::all_completed` 区分完整结束（true）与截断／强制结束无限循环（false），
到达全部轮次终点时以完整结束为准。

`GuiTweenTarget::Color(Color)` 按原生 8 位通道插值，并通过各控件自己的颜色 setter
更新图片、Loader、图形、文字或复合控件标题；文字的 `GuiTextFormat` 同步更新。
`GuiTweenTarget::Path(GPath)` 使用 `fairygui_bevy::core::transition::{GPath, PathPoint}`
创建的直线、二次/三次贝塞尔及 Catmull-Rom 路径。路径点是父容器局部坐标的绝对位置，
不额外叠加当前位置，使用原版分段长度比例；与 Position 共用 `GuiTweenProperty::Xy`，
互相替换。非有限路径和颜色保留旧补间，空路径按原版取 `(0, 0)`。
`PathPoint::new` 默认使用 Catmull-Rom，与 `spline` 相同；直线使用 `straight`。
单个样条锚点后接其他曲线类型时仍生成连接段，混合路径保留该段长度及采样。
总长度为零的路径在进度小于 1 时按原版返回 `(0, 0)`，到达 1 时取最后一段终点。
路径和颜色都支持循环、往返、暂停、调速、跳转及完成事件；
`--smoke-tween-visual` 验证实际图形、图片和文字渲染，以及抖动的运动、暂停、归位、销毁、自定义 Elastic 超调、截断完成状态及混合路径连接。

`GuiTweenTarget::Shake { amplitude }` 围绕调用时的局部位置抖动，振幅随缓动衰减，
两个轴独立选择正负方向，不累计位置偏移；取整选项不影响抖动样本。它与位置和路径
共用 XY 属性，相互替换；有限播放自然结束或 `finish` 后归位，`stop` 保留当前偏移。
暂停、时间倍率、延迟、重复、往返、跳转和完成事件沿用通用补间机制。未设置截断时，无限循环的
`finish` 仍取原版两轮处的样本，可能保留抖动偏移；非有限振幅被拒绝且保留旧播放。

Joystick 示例把指针归属、摇杆位置和回位状态保存在页面组件中，仅在触摸区域
绑定指针 observer。支持鼠标、独立触点、150 像素半径限制、区域外拖动和松手回位；
回位中再次按下会取消旧补间，完成 observer 恢复按钮和中心标记。按钮通过
`set_button_change_state_on_click(false)` 交由业务逻辑控制选择状态，窗口缩放会结束
当前手势并恢复位置。`--smoke-joystick` 验证这些交互与页面销毁。

Guide 示例通过 ECS 拥有可复用的 `GuideLayer`，用坐标查询对齐背包按钮，以
0.5 秒补间移动反向遮罩窗口。点击高亮区域内的背包会撤下引导层；页面销毁会
回收引导层和动画；窗口缩放时会重新对齐。`--smoke-guide` 验证实际开关、动画位置、
遮罩穿透、复用、缩放和销毁。
过渡方法还支持暂停/恢复、速度、反向播放和停止。临时界面也用 `GuiView`
实体管理；销毁所有者实体会自动回收对应 FairyGUI 对象树。
列表、进度条、滑动条和按钮实体分别带有 `GuiListSelection`、`GuiProgressValue`、
`GuiSliderValue`、`GuiButtonSelected` 查询组件。它们在事件发布前和同帧 Sync 后反映最新的控件状态；
状态可直接通过可变 ECS 组件写入，可以直接用 ECS 查询驱动其他业务系统。

`GuiListSelection.0` 接受逻辑行索引，写入会替换当前选择；空数组清空，重复和无效索引
按原生选择规则归一化，单选模式保留最后一个有效项。选择会联动行按钮和选择控制器，
不会自动滚动、展开树节点或生成点击事件。可与 `GuiListContent`、`GuiVirtualList` 或 `GuiTreeContent`
同批插入；选择会在内容准备后应用。虚拟列表支持尚未生成视图的离屏索引。
树内容按 key 重排时，显式重新写入相同索引也会选中新位置上的节点；仅修改内容时则保留
当前选中节点。库同步索引时不会把旧选择重放成新的写入，资源等待期间也保留显式写入的意图。

```rust,ignore
fn select_mail(mut lists: Query<&mut GuiListSelection>, target: Entity) {
    if let Ok(mut selection) = lists.get_mut(target) {
        selection.0 = vec![2];
    }
}
```

进度条的 `GuiProgressValue` 使用 `f64`，`GuiProgressState` 或 `gui.progress(entity)`
可读取范围、目标值、当前显示值、显示比例、标题类型、反向配置及补间是否运行。

```rust,ignore
gui_edit.edit(progress, |object: &mut GuiObjectMut| object.set_progress_range(0., 1.));
gui_edit.edit(progress, |object: &mut GuiObjectMut| object.set_progress(0.25));
gui_edit.edit(progress, |object: &mut GuiObjectMut| object.tween_progress(0.75, 1.));
```

`tween_progress` 对应原版 `tweenValue`：立即更新 `value()`，按线性补间推进
`displayed_value()`；替换时从旧补间当前采样值续接。`stop_progress_tween` 冻结显示，
保留目标值。直接 `set_progress` 设置不同值会取消补间，设置相同目标则保持运行。
原值允许小数和越界，条带比例夹在 0..1；数值标题按原版向下取整，图片填充模式
保持条带尺寸。范围与尺寸变化会立即重绘目标，但不停止补间，下一采样继续动画。
`set_progress_title_type` 使用 0..3，含义与滑动条相同；沿用参考库 setter 的即时重绘行为，
将类型编号作为显示值，下一次数值、范围、尺寸或补间更新会恢复对应显示。

自然结束会在控件视图实体上触发 `GuiProgressTweenComplete`，可用
`commands.entity(view).observe(...)` 接收；observer 执行前已发布本帧状态与几何。
停止、替换、不同值赋值和销毁会取消未发布的完成通知；程序赋值和补间均不触发
`StateChanged`。零时长调用立即到达目标并通知一次，非有限值和负时长丢弃。
资产等待期间可挂载初始范围和值，补间在对象就绪后调用；`--smoke-progress` 验证实际窗口中的条带
伸缩、径向填充、冻结显示、完成 observer 和销毁。

滑动条的 `GuiSliderValue` 使用 `f64`，完整状态可通过 `GuiSliderState` 或
`gui.slider(entity)` 查询。范围、小数值和输入策略通过 `Query<&mut GuiSliderState>` 设置：

```rust,ignore
if let Ok(mut state) = sliders.get_mut(slider) { // Query<&mut GuiSliderState>
    state.min = 0.;
    state.max = 1.;
    state.value = 0.25;
    state.whole_numbers = false;
}
```

程序赋值保留小数及范围外的原值，仅将显示比例限制在 0..1；整数模式只对指针输入
取整。横向和纵向条带按比例伸缩，grip 跟随导出的关联，缩放后拖动仍按控件局部位移
取值，按下不跳变。`set_slider_change_on_click(false)` 关闭轨道点击取值；
`set_slider_can_drag(false)` 暂停当前拖动，同原版，新一次 grip 按下会重新启用拖动。
`set_slider_title_type` 使用 0=百分比、1=值/最大值、2=值、3=最大值。
范围必须有限且 min <= max；初始属性组件可在资产就绪前挂载，首个视图即应用最终值和几何。
滑动条与进度条的 `min`、`max` 分别合并业务修改：只改其中一端时，另一端保留本帧
原生/直接 setter 的最新值。合并后的整对范围必须合法，否则保留当前原生范围；
同一组件中合法的数值、标题或输入策略修改仍会应用。两端保留 `f64` 精度，进度范围
更新不取消正在运行的补间，也不额外触发完成或 StateChanged。
输入导致值改变才触发 `StateChanged`，控件 observer 内可读取当前滑动条状态；
程序赋值不触发该事件。`--smoke-slider` 验证实际布局与 picking 下的缩放拖动、
小数、取整、输入开关和销毁。

grip 的按下事件在 grip 处停止冒泡，并独占该滑动条的拖动；其皮肤为按钮时仍以
grip 按钮作为稳定目标。轨道在按下时取值一次，之后拖动可交给父滚动容器，
`change_on_click=false` 也保留父滚动。鼠标和触摸共用这些规则，触摸状态变化保留
原触摸 ID，第二根手指不能接管已占用的 grip。`--smoke-slider-scroll` 验证虚拟列表
中实际 Slider 行的按下冒泡、轨道滚动和 grip 独占拖动。

下拉框实体带有 `GuiComboBoxState`，也可用 `gui.combo_box(entity)` 读取选项、value、
选中索引、可见项数、展开方向、绑定控制器以及当前 dropdown/list 视图。
通过 `Query<&mut GuiComboBoxState>` 修改数据和选择：

```rust,ignore
if let Ok(mut state) = combos.get_mut(combo) { // Query<&mut GuiComboBoxState>
    state.items = vec!["Apple".into(), "Banana".into()];
    state.values = vec!["apple".into(), "banana".into()];
    state.selected_index = 1;
}
```

`set_combo_selection` 按索引选择；不存在的 value 会取消选择，`None` 选择第一个空 value。
items、values 和 icons 独立，不要求等长。更新 items 会保留或收拢当前索引，空表取消
选择；`set_combo_icons(None)` 移除图标数组并保留当前显示图标，短数组不覆盖其范围外
的有效选项图标。`set_combo_visible_item_count`、`set_combo_popup_direction` 调整下次展开，
`GuiComboBoxState.selection_controller` 按名称绑定当前逻辑父组件上的控制器，`None` 解除绑定。
移动下拉框会保留原控制器身份；原拥有者销毁后，可设置新绑定。同帧修改绑定和选中索引时，
先应用新绑定，再更新选择；items 修改引起的索引收拢也会先于明确修改的 `selected_index` 生效。
选中索引与控制器双向联动，超出控制器页面数的索引不会改变控制器。

FUI 实例会在构建期把标题、图标和标题颜色直接应用到实际子控件，支持嵌套
Label／Button 标题。null 图标保留模板显示，空字符串清空；空选项表且未指定标题时
保留模板文字。实例选择在父控制器初始页应用后确定，后续 ECS 修改不会被实例数据覆盖。

同原版，programmatic setters 不发出 `StateChanged`；真实选择或重选都会触发控件的
`GuiStateChanged` observer，observer 内可直接读取当前 `GuiComboBoxState`。选项修改在下次
展开时刷新弹层内容，隐藏保留弹层视图，销毁下拉框拥有者时一并回收。
`--smoke-combo` 验证实际菜单导航、选择/重选、value 设置、数据替换、弹层复用、
导出实例的嵌套标题颜色、初始父控制器选择、运行期修改与回收。

虚拟列表可直接在列表视图实体上挂 `GuiVirtualList`，同步行测量由插件负责：

```rust,ignore
if let Some(list) = gui.child_by_name(root_entity, "mailList") {
    commands.entity(list).insert(GuiVirtualList::new(1000, |index, row| {
        row.set_text(&format!("Mail {index}"));
        row.set_controller_page("IsRead", i32::from(index % 2 == 0));
        if let Some(mut time) = row.child_by_path("timeText") {
            time.set_text("5 Nov 2015 16:24:33");
        }
    }));
}
```

渲染器只处理可见行，`GuiListItem` 可设置文本、图标、控制器、尺寸和轴心，按路径
访问子控件；尺寸在计算最终可见范围前生效。回调要求 `Send + Sync`，可捕获业务
数据快照。通过 ECS 修改 `item_count`、`set_renderer` 或替换组件，会刷新当前行；
数量和渲染器一起修改时，先更新数量，旧索引不会访问新的短数据集。
外部共享数据更新后也可用 `Mut<GuiVirtualList>::set_changed()` 请求重绘。

可通过 `.with_item_size(Vec2::new(width, height))` 配置原版 `virtualItemSize`，之后直接修改
`GuiVirtualList.item_size`。它影响自动推算的行列数、`resize_list_to_fit` 和新分配项的估算尺寸；
已有项的缓存尺寸和滚动步长保留。`None` 停止指定基准，不恢复原模板尺寸。非正数或非有限值
会报告 `InvalidGeometry`，保留上次有效基准。实际基准位于 `GuiVirtualListState::info()`
返回的 `item_size` 中；已初始化的列表也可通过 `GuiObjectMut::virtual_item_size` / `set_virtual_item_size` 读写。

Both/Height 自动尺寸文本默认在原生布局前同步测量，文字修改会在本帧更新气泡等
关联对象，再由列表计算行高；无需再发送单独的测量命令。根创建时也会先测量再
生成视图，`Initialize` 能读到已经就绪的文字尺寸。普通列表和虚拟列表的 renderer
返回时会测量整行；回调内部需要立即读取尺寸时，仍可调用 `ensure_size_correct()`。
普通字体支持富文本样式、内联图片及导出的最大宽度换行，并按目标窗口与
`UiScale` 的实际倍率测量；位图字体复用原生测量器。
普通 ECS 系统也可调用 `GuiObjectMut::ensure_text_size()` 立即测量。自动尺寸字段会随文字、
字体或资源变化重新测量，字体未就绪时保留尺寸并重试；固定尺寸、缩小和省略模式
保持原有策略。`--smoke-item-provider` 覆盖混合模板、长文本、内联图片、右对齐
和行高关联，以及滚动复用、事件索引和回收。

不同数据行可以用不同模板，通过 `.with_item_provider(|index| Some(url))` 选择。
支持本包条目名和已注册包的 `ui://` 地址；`None` 或空字符串使用导出的默认模板。
例如左右聊天行可返回 `ui://Chat/chatLeft` / `ui://Chat/chatRight`，无须访问运行时。
`set_item_provider` 修改现有回调，`clear_item_provider` 恢复默认模板；模板别名先
归一化，再按模板复用对象与视图。换模板保留逻辑选择，循环列表的 provider 同样
只接收逻辑索引。跨包资源未就绪时报告 `MissingResource`，包注册后自动重试，
`GuiVirtualListState::error()` 会反映当前刷新结果，恢复成功后清除旧错误。

ListEffect 使用 `GuiListContent` 创建十封邮件，配置已读/领取页和时间文字；在
`GuiSchedule::AfterLayout` 查询初始可见行，通过 `play_transition_with_options` 每隔
0.2 秒播放导出的 `t0`，等待期间隐藏对应行。效果只在创建后启动一次，滚动进入的
其他行保留普通显示。`--smoke-list-effect` 验证错开播放、最终位置、点击选择和销毁。

包内组件可以注册为应用的 ECS 扩展，对应原版 `UIObjectFactory.setExtension`：

```rust,no_run
use bevy::prelude::*;
use fairygui_bevy::prelude::*;

#[derive(Component, GuiExtension)]
#[gui(url = "ui://VirtualList/mailItem")]
struct MailItem {
    #[gui(path = "timeText")]
    time: Entity,
    #[gui(path = "")]
    view: Entity,
    #[gui(path = "optionalBadge")]
    badge: Option<Entity>,
    // Unannotated application fields start with Default::default().
    opened: bool,
}

fn register(app: &mut App) {
    app.register_gui_extension::<MailItem>()
        .register_gui_extension_at::<MailItem>("ui://ListEffect/mailItem");
}
```

注册支持 `ui://包名/条目名` 与 `ui://包ID条目ID`，同一资源优先匹配 ID 地址。
注册可在插件和包加载前完成，替换注册只影响之后创建的视图。扩展挂在控件视图
实体上，根拥有者可通过 `GuiReady` 找到；`path` 使用精确子控件路径，空路径
绑定当前实体，`Option<Entity>` 允许缺失。必需路径缺失时不会插入半成品组件，
`GuiExtensionState::error()` 提供原因，原生控件仍保留。

使用 `#[gui(url = "...", on_construct = bind_mail)]` 可指定接收
`&mut bevy::ecs::system::EntityCommands` 的构建钩子，用于附加 observer 或发送
属性组件。也可手动实现 `GuiExtension`，自定义 `construct` 和 `on_construct`。
构建按子组件到父组件的顺序执行一次：根扩展在 `GuiSchedule::Initialize` 前就绪，
列表新增行在 `AfterLayout` 前就绪；该阶段滚动产生的行也在同帧投影前构建。
普通根、窗口、嵌套组件、跨包 Loader 和列表模板共用注册，归池或离台不重新构建，
销毁视图会回收扩展组件。`ListEffect` 通过自动绑定的 `MailItem` 播放邮件动画，
首帧检查同时验证时间控件绑定。

`GuiVirtualListState` 提供 `info()` 布局统计和 `error()` 配置错误，Sync 后可读取。
`.looping()` 使用原生六份循环记录，回调仍接收逻辑索引；普通/循环模式在首次
初始化后固定，尝试切换会报告 `LoopModeMismatch` 并保留原来的渲染逻辑。
移除组件会清空逻辑行、释放回调，原生行池保留至列表拥有者销毁；重新挂组件可复用
池中的对象和视图。控件的创建、渲染器配置和行视图生成都由插件执行。

所有列表及树控件上的 `GuiListState` 提供逻辑条目数、当前实体行 `items()` 和
`first_item_in_view()`；行实体上的 `GuiListRow` 提供所属列表、当前逻辑索引和虚拟
记录索引。滚动条、刷新头尾和池中行不属于当前实体行；同一行实体复用时索引自动
更新，归池时移除 `GuiListRow`。也可通过 `gui.list(root_or_view)` 查询列表状态。

导出的树节点会自动创建行视图，并应用标题、图标、名称、选中标题/图标和控制器
页面。`GuiTreeState`（或 `gui.tree(entity)`）提供逻辑节点、父索引、层级、文件夹
状态、展开状态、可见节点和选中节点；行上的 `GuiTreeNode` 提供所属树与逻辑索引。
`GuiTreeNode.expanded` 可直接写入；叶节点保持原生恒展开，文件夹修改后立即更新后代可见性与布局，
原生点击或控制器改变展开状态也会同步回字段。
树控件的可写 `GuiTreeSettings` 提供 `indent` 和 `click_to_expand`，可用 `gui.tree_settings(entity)` 查询。
按原版赋值规则，缩进在创建单元格时读取；修改后已有行的 `indent` 子控件保留尺寸，新增行使用新值。
点击策略 `0` 只允许箭头展开，`1` 点击文件夹切换，`2` 保留原版未实现双击切换的行为。
节点逻辑索引在展开/收起间保持稳定；`node_at_visible_index` 和
`visible_index_of_node` 可在稳定索引与原版可见子项索引间转换。树的
`GuiListItemClick.index` 使用当前可见子项索引，`select_tree_visible_node` 可按该索引选择；
通用列表选择 API 与 `GuiListSelection` 对树也使用可见子项索引。`select_tree_node` 和
`GuiTreeState.selected_nodes()` 仍使用稳定逻辑索引。收起的行保留实体但隐藏并从布局中折叠。

```rust,ignore
gui_edit.edit(tree, |object: &mut GuiObjectMut| object.collapse_tree());
gui_edit.edit(tree, |object: &mut GuiObjectMut| object.select_tree_node(3, true));
```

`select_tree_node` 会展开祖先再加入选择；`set_tree_expanded`、`toggle_tree_node`、
`expand_tree` 和 `collapse_tree` 控制展开。全部收起包含顶层文件夹，顶层行仍显示。
`expand_tree_branch(index)` / `collapse_tree_branch(index)` 对指定文件夹及其全部后代文件夹
操作，使用当前内容的逻辑前序索引；可从行上的 `GuiTreeNode::index()` 取得。祖先与其他分支
保留状态，隐藏分支也会更新，但不会因此展开祖先。行实体保留，收起分支只清除该分支中
变为隐藏的选择；重复操作、叶节点及无效索引返回 `false`。
箭头的 `expanded` 控制器与节点状态双向同步；行点击遵循包的 `clickToExpand`
配置。状态在 Publish 前、AfterLayout 前和 Sync 末尾刷新，未变化时保留变更标记。
`--smoke-tree` 验证导出树的真实点击、缩进、布局折叠、隐藏节点选择和回收。

动态树在控件视图上挂 `GuiTreeContent`，用嵌套数据表达层级，无需操作底层对象：

```rust,ignore
commands.entity(tree).insert(GuiTreeContent::new(vec![
    GuiTreeItem::folder("documents", "Documents", vec![
        GuiTreeItem::leaf("readme", "README.md"),
    ]),
]));
```

key 在整棵树内唯一；相同 key、模板和节点类型会复用行实体，调整顺序后选择状态
跟随对应行，删除的节点回收视图。`GuiTreeState::node_by_key` 可查询当前节点。
新文件夹默认收起；`expanded: None` 保留用户展开状态，`Some(bool)` 在应用配置时
指定展开状态。`icon: Some(url)` 赋图标，空字符串清除，`None` 保留皮肤或当前图标。
`template` 可指定本地模板名或已登记的 `ui://` URL，默认使用树的默认项。

修改组件后按 key 更新，重复 key、无效层级或模板错误会保留当前树，并在
`GuiTreeContentState::error()` 报告。模板缺失或构造失败会自动重试，期间保留旧内容、
行实体和展开状态，同批写入的 `GuiListSelection` 等待新内容就绪后再应用；结构校验错误
仍需修改配置或标记变更后重试。显式 `ui://` 模板也可用于没有导出来源信息的树。移除配置组件保留
当前内容和 key，重新挂载可继续复用；空内容回收全部数据行。TreeView 右侧的
动态文件夹和文件已使用这套接口。`GuiClickItem` 在列表/树实体上发布一次，
observer 可直接查询本次选择和行文本。

依赖本帧列表布局的装饰系统可放入 `GuiSchedule::AfterLayout`。这是投影前的
阶段：原生列表刷新、行视图创建后，插件先更新逻辑层级、几何、文本、滚动及列表
快照，再运行业务系统，最后同步其组件修改并投影视图。循环列表示例
在此查询实际行并修改缩放和序号文本组件，业务不借用 `GuiRuntime`。
该阶段早于 Bevy 的 PostUpdate 布局及文本测量；改变可见范围或行生成的配置应在
`Update` 或 `Initialize` 修改，使本帧原生列表布局能使用它们。

普通列表可挂 `GuiListContent`，用同一套行接口配置全部数据行：

```rust,ignore
commands.entity(list_entity).insert(GuiListContent::new(6, |index, row| {
    row.set_text(&format!("Item {index}"));
}));
```

更新配置会重绘所有行，前面的行保持对象和实体。`.with_item_provider(|index| Some(url))`
可为新增行选择模板，支持本包名称及已登记包的 `ui://` 地址；`None` 或空字符串使用默认模板。
`set_item_provider` / `clear_item_provider` 修改后续新增行的策略，现有行的模板保持不变。
缩减时尾部行进入列表自己的 FIFO 池，保留实体和业务子节点；再次增长时按模板复用，
重新显示并重置行按钮的选择状态。列表销毁时清理池内全部子树，普通列表切换为虚拟列表
也继续使用同一个池。滚动条、刷新头尾始终排除在数据行之外。移除组件会释放回调并
保留当前内容和池；`item_count = 0` 清空活动行。
`GuiListContentState::error()` 提供配置错误；增长时若模板缺失，已有内容保持不变。
配置只适用于普通 List，树和虚拟列表会报错，`GuiVirtualList` 的配置优先。
业务数据更新后可替换渲染器、替换组件或标记组件已变更。缺失的跨包模板登记后会自动
重试并清除资源错误；新增模板会先全部解析和构造，失败时保留现有内容、池的 FIFO 顺序及缓存行的可见状态。
资源等待期间的 `GuiListSelection` 写入会保留到对应内容就绪，避免选中新索引时提前清除旧内容的选择。

`GuiControllers`（或 `gui.controller(entity, "c1")`）提供当前和上一个页面索引、
页面 ID 及名称表。选中页可通过 ECS 组件直接修改；页面表、名称与上一个页面保持只读。

```rust,ignore
fn change_page(mut controls: Query<&mut GuiControllers>, view: Entity) {
    if let Ok(mut controls) = controls.get_mut(view)
        && let Some(page) = controls.get_mut("c1")
    {
        page.selected_index = 1;
        // 也可使用 page.set_selected_page_id("exported-page-id")
        // 或 page.set_selected_page_name("Settings")。
    }
}

commands.spawn((
    GuiView::from_package(asset_server.load("ui/Basics.fui"), "Demo_Controller"),
    GuiControllers::new([("c1", 1), ("c2", 0)]),
));
```

拥有者上的初始页会等待资源加载，在 `Initialize` 前应用，并回填导出的页面表。
未指定的控制器保留模板初始页，不存在的控制器名被忽略；初始按名称/ID 选择需等待
页面表就绪。按不存在的页面名称选择时回到第一页，不存在的 ID 取消选择。
越界索引规范化为 `-1`，表示未选中。每帧只应用业务修改的选中页，调用原生切页逻辑，
包括齿轮、关联按钮、下拉框、列表选择、分页和控制器动作；不会直接覆盖底层字段。
按钮或滚动带来的页面变化在 Publish 前回写，因此 observer 可读取本帧的选中页，
再通过组件修改另一个控制器；Initialize、AfterLayout 的修改也会在本帧渲染前应用。
未变化的组件保留变更标记，无控制器的控件不带该组件。下拉刷新示例使用该方式更新
头尾状态；`--smoke-controllers` 验证真实按钮、齿轮动画和同帧 observer 修改。

下拉刷新可直接观察 `On<GuiPullDownRelease>` 或 `On<GuiPullUpRelease>`，分别对应
头部和尾部释放；事件只投递给滚动容器，不向父级冒泡。两个方向的类型也分别实现
`Message`，可在 `Update` 使用 `MessageReader`，`entity` 直接提供滚动容器实体。
`GuiScrollState::header()`、`footer()` 提供刷新控件实体、当前尺寸和导出尺寸，
另可读取刷新轴向及头尾锁定尺寸。在 `Update` 通过 `GuiMut` 直接锁定：

```rust,ignore
gui_mut.get_mut(release.entity).unwrap()
    .lock_scroll_header(header.source_size.y);
```

`lock_scroll_footer` 同样按逻辑像素锁定尾部，尺寸为零时解锁。方法立即执行，
在 Update 调用会让松手后的第一个滚动动画 tick 使用正确边界。目标须为
已经构建的滚动容器视图或根拥有者；`GuiMut::get_mut` 对未就绪目标返回 `None`。
锁定方法在尺寸改变时返回 `true`，对非滚动对象、负数或非有限尺寸返回 `false`。
下拉刷新示例的页面切换、延迟加载、增加普通行和解锁全部通过 ECS 完成。

窗口用独立的 `FairyGuiWindow` 实体拥有资产和对象树：

```rust,ignore
let mut window = FairyGuiWindow::new(assets.load("ui/Basics.fui"), "WindowA");
window.visible = false;
window.modal = true;
let owner = commands.spawn(window).id();
// 在业务系统中通过 Query<&mut FairyGuiWindow> 修改：
windows.get_mut(owner).unwrap().visible = true;
```

资产就绪后插件创建原生窗口，按约定识别 `frame`、`content`、`closeButton` 与拖动区，
默认在 `GuiInputSettings` 选择的窗口内居中。组件的 `visible`、`modal`、`draggable`
可动态修改；`center_on_create = false` 保留导出位置。不要在同一实体上同时挂
`GuiView` 和 `FairyGuiWindow`，两者分别拥有独立界面。

显示、隐藏、模态与拖动开关直接修改 `FairyGuiWindow`；资产等待期间保留最新组件值。

也可以直接创建不依赖包资产的空窗口，相当于原版 `new Window()`：

```rust
let window = commands.spawn(
    FairyGuiWindow::empty()
        .with_size(Vec2::new(480.0, 320.0))
        .with_position(Vec2::new(100.0, 80.0)),
).id();
let body = commands.spawn(
    GuiView::from_type(ObjectType::Component)
        .with_parent(window)
        .with_size(Vec2::new(480.0, 320.0)),
).id();
```

`FairyGuiWindow::default()` 同样创建空窗口。`asset: None` 表示无资产，
`Some(handle)` 与 `item_name` 指定包模板；两种来源切换时重建窗口。
`position`、`size` 保存创建或后续修改时的几何请求，仅在字段变化时应用，
不会在每帧覆盖拖动等运行时变化。创建时先应用尺寸，再执行默认居中；显式位置优先。
空窗口可通过 `GuiMut::set_window_content` 装入包组件，也可直接挂载普通子对象。
空窗口等待面板可以使用已注册包的完整 `ui://` 地址；有包内容时也可使用内容包的本地模板名。
`--smoke-empty-window` 验证空窗口装入包内容后的实际拖动、关闭、尺寸联动、复用与销毁。

已就绪窗口可以通过 `GuiMut::set_window_content(window, Some(content))` 更换内容组件，
两个参数都使用 Entity，窗口参数接受拥有者或根视图。内容必须是已生成的容器；返回
`false` 表示目标未就绪、不是容器或会造成父子循环，窗口保持原状。传 `None` 移除当前内容。
旧内容只脱离窗口，不销毁，可以重新装回；窗口采用新内容尺寸，并为内容建立 Size 关系，
之后修改窗口的 `GuiTransform.size` 会同步到内容。新内容的直接子组件 `frame` 用于查找
`closeButton`、`dragArea` 和 `contentArea`，结果在同步后反映到 `GuiWindowState`。
已存在于窗口下、但不属于旧内容的其他子对象会保留。如果内容来自 `GuiView`，
会一并更新其 `parent` 和 `active` 配置，避免下一帧挂载同步把内容放回旧位置。
同一批操作只同步最终挂载结果；调用后应用显式修改的挂载配置会保留。
独占系统中可调用 `world.gui_set_window_content(window, Some(content))`，返回前即完成配置同步。

```rust
fn replace_content(mut gui: GuiMut, panel: Res<PanelEntity>, content: Res<ContentEntity>) {
    gui.set_window_content(panel.0, Some(content.0));
}
```

按原版行为，移除内容不清空部件引用；新内容没有 `frame` 时只清空窗框引用；
有 `frame` 时则替换三个部件引用，包括缺失项。窗口等待层在再次请求显示时
根据新内容区域布局，没有内容区域时使用整个窗口尺寸。

对已就绪窗口，`gui_mut.get_mut(owner)` 返回的对象支持 `bring_window_to_front()` 和
`center_window(false)`，也接受窗口根视图实体。
普通控件使用 `center(false)` 在逻辑父级内居中，无父级时使用 FairyGUI 视口；
窗口的 `center_window(false)` 始终使用视口并按原版规则取整。传入 `true` 会添加
水平和垂直居中关联，跟随目标尺寸变化；有逻辑父级的控件还会在自身尺寸变化时
补偿位置，无父级的顶层 `GuiView` 自身改尺寸后可再次调用 `center`。后续调用 `false`
不会删除已有关系，可用关系 API 显式移除。普通控件保留半像素位置，窗口初次
居中取整后保留该偏移，后续关系驱动的位置允许半像素。方法立即执行，视口会在
同步时跟随 `GuiInputSettings` 选择的 Bevy 窗口尺寸。

```rust,ignore
fn center_panel(mut gui: GuiMut, panel: Res<PanelEntity>) {
    if let Some(mut panel) = gui.get_mut(panel.0) {
        panel.center(true); // 居中，并随父级和自身尺寸变化保持居中关联
    }
}
```

点击窗口内容会在 `GuiMouseDown` 冒泡到窗口时置顶，鼠标左键和触摸使用相同规则。
子控件调用 `event.propagate(false)`，或滑动条滑块、滚动条截断按下事件时，不会触发置顶。
全局默认值对应原版 `UIConfig.bringWindowToFrontOnClick`，默认为 `true`：

```rust,ignore
config.window.bring_to_front_on_click = false;
window.bring_to_front_on_click = Some(true); // 单个 FairyGuiWindow 覆盖
```

`FairyGuiWindow.bring_to_front_on_click = None` 使用该窗口创建时捕获的全局值；
之后修改全局配置只影响新窗口。把单个窗口从 `Some(...)` 改回 `None` 会恢复其捕获值。
关闭点击置顶仍可拖动标题栏，显式 `bring_window_to_front()` 也继续有效。
窗口置顶只调整窗口间的顺序，保留上方的菜单和下拉弹层；普通窗口不会越过上方的模态窗口。
`GuiWindowState::bring_to_front_on_click()` 返回当前生效值。

窗口关闭按钮通过 `GuiClick` observer 执行隐藏，并保留窗口和内容供再次显示。
子控件在事件到达关闭按钮前调用 `event.propagate(false)` 可以阻止关闭；
在关闭按钮自身停止冒泡只阻止后续祖先接收事件，仍会执行按钮上的关闭监听。
关闭按钮按当前绑定识别，可以位于窗口之外，也可以由多个窗口共用。

自定义窗口部件可直接通过 ECS 实体绑定或清空，不需要取窗口索引或原生对象 ID：

```rust,ignore
// window、close、title 和 body 都是已就绪的拥有者或视图实体。
gui.set_window_close_button(window, Some(close));
gui.set_window_drag_area(window, Some(title));
gui.set_window_content_area(window, Some(body));

// 解除绑定，不销毁控件。
gui.set_window_close_button(window, None);
gui.set_window_drag_area(window, None);
```

三个方法立即修改绑定，`GuiWindowState` 在下一次同步反映结果。目标未就绪、拥有者已更换资源、
实体不存在或目标不是窗口时返回 `false`，保留原绑定。独占系统可调用对应的
`world.gui_set_window_close_button`、`world.gui_set_window_drag_area` 和 `world.gui_set_window_content_area`。
更换拖动区域会取消旧区域捕获的拖动；Graph 拖动区域会初始化为透明命中矩形。
更换内容区域在下一次等待请求时应用到等待面板，清空后使用整个窗口尺寸。
底层 `GuiRuntime` 的关闭按钮和拖动区域设置接口也改为接收 `Option<GObjectId>`。

对已就绪窗口，`show_window()` 按原版 `Window.show()` 显示或重新置顶，
`toggle_window()` 按 `toggleStatus()` 在最上方时隐藏，否则显示或置顶：

```rust,ignore
fn toggle_inventory(_: On<GuiClick>, mut gui: GuiMut, inventory: Single<Entity, With<InventoryWindow>>) {
    if let Some(mut window) = gui.get_mut(*inventory) {
        window.toggle_window();
    }
}
```

这两个操作同时接受窗口拥有者和根视图。未加载的目标返回 `None`，非窗口对象返回 `false`。
`GuiWindowState::is_top()` 判断窗口是否为当前父容器的最后一个子对象；菜单或下拉弹层在上方时为 `false`。
与 `bring_window_to_front()` 只调整窗口之间的顺序不同，显式 `show_window()` 可以移到普通弹层上方。
显示时只修正完全移出舞台的坐标，部分露出及刚好位于边界的窗口保留位置；判断使用未缩放宽高。
重复显示保持对象、视图和模态等待状态，仅隐藏后重新显示时触发新的 `GuiWindowShown`。

`GuiWindowState::is_top_window()` 只比较窗口之间的层级，忽略菜单、提示和模态遮罩。
`GuiQuery::top_window()` 返回已同步状态中的最上层窗口视图；`GuiMut::top_window()`
读取立即生效的运行时状态，因此同一系统中修改窗口顺序后即可获得新结果。没有显示窗口时返回 `None`。

通过 `GuiMut` 可以批量隐藏窗口，返回实际隐藏的数量：

```rust,ignore
fn close_regular_windows(mut gui: GuiMut) {
    let hidden = gui.hide_non_modal_windows(); // 保留模态窗口
    // gui.hide_all_windows();                // 包括模态窗口
}
```

这两个方法只处理已经挂载到舞台的窗口，保留窗口对象和 ECS 视图，之后仍可调用
`show_window()`。被隐藏窗口的等待请求会清除；保留下来的模态窗口及其等待面板继续显示。
普通弹层、提示、全局等待层和尚未加载的窗口请求不受影响，重复调用返回 `0`。

模态窗口会在其下方显示一个覆盖舞台的半透明遮罩；多个模态窗口共用同一遮罩，
它随最上层模态窗口调整位置，最后一个模态窗口隐藏后撤下并保留供下次复用。
舞台尺寸变化时遮罩同步伸缩，菜单和下拉框不把遮罩计入自己的弹层栈。
创建舞台前可通过 `GuiConfig.root.modal_layer_color` 设置默认色；默认值为
`rgba(33, 33, 33, 0.2)`。已有遮罩的颜色可以直接通过 ECS 修改：

```rust,ignore
fn tint_modal_layer(mut layers: Query<&mut GuiGraph, With<GuiModalLayer>>) {
    for mut layer in &mut layers {
        layer.fill_color = Color::srgba(0.1, 0.15, 0.25, 0.4);
    }
}
```

`GuiWindowState` 在拥有者和根视图上提供显示、模态、拖动状态及窗框/内容/关闭按钮
实体，也可通过 `gui.window(entity)` 查询。窗口拥有者支持 `GuiQuery` 的层级和属性
查询。原生关闭按钮会隐藏 ECS 窗口，并把组件的 `visible` 更新为 false；再次显示
复用同一对象和实体。移除组件或销毁拥有者才会回收整个窗口，模态切换保留窗口层级。
可将拥有者作为其他业务实体的子实体，让其销毁时一起回收。Basics/Window 的两个
按钮使用这一套 API；`--smoke-windows` 验证真实关闭按钮、复用、拖动、居中、越界修正、显示/切换/最上层查询、批量隐藏和销毁。

Bag 示例也通过子实体拥有 `BagWin` 窗口，每次打开生成 45 条物品数据，由
`GuiVirtualList` 渲染当前分页。点击行的 `GuiListItemClick` observer 直接读取该行图标，
更新预览 Loader 和地址文字；使用官方示例的十张外部 PNG。关闭窗口保留视图，
关闭所属页面则连同物品行和窗口一起回收。`--smoke-bag` 验证真实按钮/行点击、
外部图片解码、第三页与页控制器联动、关闭重开和页面销毁。

可通过 `GuiConfig.window_modal_wait` 统一配置窗口等待面板：

```rust,ignore
app.insert_resource(GuiConfig {
    window_modal_wait: Some("ui://ModalWaiting/WindowModalWaiting".into()),
    ..default()
});
```

窗口的 `modal_wait: Some("WindowModalWaiting".into())` 覆盖全局默认值，`None` 使用
全局配置。两者都支持当前窗口包内的模板名和已登记包的 `ui://` 地址。
全局模板在首次需要面板时读取，已创建的面板继续复用，不因全局设置变化而替换；
尚未成功创建面板的活动请求会在全局配置变化后重试。修改窗口自身的 `modal_wait`
仍会回收旧面板，并重新解析当前配置。
设置 `modal_wait_request = Some(request)` 后才创建面板；
设置为 `None` 关闭。`window.close_modal_wait(request)` 只关闭匹配的非零请求，
传零可结束任何请求，避免旧异步任务误关新等待。加载前也可声明等待请求。
等待面板在 `frame/contentArea` 内覆盖内容，标题栏和关闭按钮仍可使用；存在显式
`frame/dragArea` 时窗口优先使用它。没有内容区域时使用窗口的内容组件或整个窗口。

`GuiWindowState` 提供 `is_modal_waiting()`、`modal_wait_request()`、
`modal_wait_pane()` 和 `modal_wait_error()`。模板解析失败仍保留逻辑等待请求，
不会生成遮挡面板；登记依赖后重新给 `modal_wait_request` 赋值可重试。未配置模板时也仅记录请求。
关闭等待会撤下面板并保留对象和实体，再次等待复用它；隐藏窗口会同时结束等待。
替换面板模板回收旧面板，销毁窗口也会回收已经撤下的面板。菜单的 `ShowMenu.source`
现在同样接受窗口拥有者，并按窗口资产来源解析模板、保留资产等待请求；普通弹层的
显示和隐藏弹层使用 `GuiPopup`，原生窗口的显示直接修改 `FairyGuiWindow.visible`。
ModalWaiting 示例使用全局窗口模板，Open Window / Refresh 按钮通过 ECS 驱动三秒等待，专项窗口
回归可运行 `--smoke-window-wait`。普通文字按原版不作为鼠标命中目标，父控件仍可
接收点击；富文本链接与输入框继续使用各自的交互路径。

全局等待使用独立的可写资源，覆盖整个舞台：

```rust,ignore
let mut wait = GuiGlobalWaitSettings::new(
    assets.load("ui/ModalWaiting.fui"), "GlobalModalWaiting",
);
wait.visible = true;
wait.message = Some("Loading".into());
commands.insert_resource(wait);
// 后续业务系统通过 ResMut<GuiGlobalWaitSettings> 直接修改：
wait_settings.visible = false;
```

任务结束后设置 `visible = false` 撤下遮罩，保留对象和视图供下次复用。

`message` 写入模板自身的原生文本属性；无文本属性的组件会忽略它。
修改文字不会重建面板，设为 `None` 会清空文字；隐藏期间也可更新配置。
模板可用本包名称或已登记包的 `ui://` 地址。请求会等待资产，解析失败可从
`GuiGlobalWaitState::error()` 查询；未创建成功的请求不会拦截输入。状态资源还提供
`is_requested()`、`is_waiting()` 和 `view()`，隐藏后仍可查询保留的实体。

遮罩按输入设置选择的窗口持续调整尺寸，位于原生窗口、菜单和普通界面上方，
鼠标、触摸、滚轮和文本焦点沿统一输入规则拒绝下层目标。全局等待独立于窗口的
模态状态及弹出栈。`visible = false` 取消等待中的请求并保留已创建面板；
移除 `GuiGlobalWaitSettings` 资源同时回收隐藏的面板。更改或清空模板会回收旧面板，
`visible = true` 时会尝试新的配置。资源在窗口和弹层同步后应用。
无 Bevy 窗口时沿用舞台尺寸，首次默认 1280×720。

ModalWaiting 示例进入时显示三秒全局等待，随后可以打开窗口并执行局部等待；页面
提前销毁会取消示例计时并撤下全局遮罩。`--smoke-window-wait` 同时验证全局遮挡、
真实点击拦截、窗口缩放及三秒后恢复，再验证单个窗口的等待行为。

工具提示使用独立模板，等价于原版 `UIConfig.tooltipsWin`：

```rust,ignore
commands.insert_resource(GuiTooltipSettings::new(
    assets.load("ui/Common.fui"), "Tooltip",
));
commands.entity(button).insert(GuiTooltips(Some("Open settings".into())));
```

模板应有 text/title 属性，也支持已登记的 `ui://` 地址。编辑器导出的 `tooltips`
自动生效，`GuiObjectInfo::tooltips()` / `gui.tooltips(entity)` 可读取当前配置。
鼠标悬停 100 毫秒后读取当前文字并显示；离开、隐藏、失去窗口焦点、被模态层阻挡
或销毁来源时隐藏。默认放在鼠标位置加 `(10, 20)`，按原版边缘规则调整，显示后
不随鼠标移动。子控件共享最近祖先的提示，切换其内部子节点不会重置延迟。

业务通过 `GuiTooltip` 系统参数直接控制提示：

```rust,ignore
fn show_help(_: On<GuiClick>, mut tooltip: GuiTooltip) {
    tooltip.show("Open settings", Some(Vec2::new(40., 80.)));
}
```

`show_view(entity, position)` 使用已有根拥有者、窗口拥有者或控件视图。`position: None` 使用
鼠标偏移，显式位置为窗口逻辑坐标，经舞台坐标转换后定位。提示与 popup 栈独立，
鼠标和触摸输入穿透提示；指针按下会隐藏当前提示，但保留尚未触发的悬停计时。
`hide()` 立即摘下当前提示并保留默认模板，`dispose()` 还会回收它并取消当前悬停计时。
`show` / `show_view` 返回是否接受请求，无效坐标或视图不会替换当前提示。
自定义视图在隐藏后从舞台摘下，生命周期仍由原拥有者管理，所属页面销毁会回收
已摘下的自定义子控件。
拥有者更换模板时，新请求等待新视图就绪，不会先显示旧视图。移除配置后再插回
相同配置也会取消旧请求；重插后发出的请求归属新配置，等待下一次拥有者同步。

`GuiTooltipState` 提供请求、实际显示、视图、悬停来源和错误状态；默认模板等待资产
期间保留请求，配置更正后自动重试。调用立即修改运行时请求，`is_requested()` 和
`is_showing()` 读取即时状态；资源快照和 Bevy 视图在 Sync 刷新。可在 `Update`、
`Initialize` 或 `AfterLayout` 调用并在本帧投影视图；隐藏或销毁会立即取消等待资产的
请求。与 `GuiMut` 同时使用时，通过 `ParamSet<(GuiMut, GuiTooltip)>` 分别借用运行时。
`--smoke-tooltip` 验证真实悬停、边缘定位、复用及提示覆盖按钮时
的点击穿透。

资源分支和高清替代资源通过 `GuiConfig` 配置：

```rust,ignore
fn configure_resources(mut config: ResMut<GuiConfig>) {
    config.package_branch = "night".into(); // 空字符串关闭分支
    config.content_scale_level = None; // 自动选择；Some(0) 强制基础分辨率
}
```

自动等级按输入窗口的 DPI × `UiScale` 计算，1.5／2.5／3.5 分别选择 1／2／3 级。
分支按名称在每个包中查找，高清项缺失时保留当前分支资源。图片和序列帧保留分支的
逻辑尺寸，显示内容可使用高清项；原始包／条目身份保持稳定，类型绑定和对象池仍使用
原资源地址。Loader 按其选中内容的尺寸布局，位图字体的图片字形保留逻辑字形尺寸。
更改配置影响后续资源请求，已有对象保持原选择；修改 Loader URL、重试加载或更换字体
会使用新配置。分帧构建的资源选择在开始构建时保留到完成。
富文本内嵌 `ui://` 图片按原版 GHtmlImage 直接读取指定条目；需要变体时使用变体地址。

普通和位图富文本也支持外部 Laya `.atlas` 动画，例如
`<img src="effects/status.atlas" width="40">` 或 `[img]effects/status.atlas[/img]`。
图集 JSON 和图片通过 `AssetServer` 异步加载，图片相对图集路径解析，支持多张图片、
裁剪偏移和 `meta.scale`；宽高按独立显式轴／第一帧自然尺寸参与文本测量。
`animation.interval`、`repeatDelay`、`wrapMode` 和 `frameDelays` 驱动正放、倒放、往返及延迟。
动画逐帧更新现有图片实体，离开舞台时暂停；替换文本或销毁控件会回收对应图片和播放器。

包的全局变量通过 `GuiConfig.package_variables` 配置，对应原版 `UIPackage.setVar`：

```rust,ignore
fn configure_pages(mut config: ResMut<GuiConfig>) {
    config.package_variables.insert("language".into(), "zh-CN".into());
}
```

在编辑器中把控制器首页设为变量 `language`、页面名称设为 `zh-CN`，构建时就会
选中该页并立即应用初始齿轮。变量值使用页面名称，变量缺失或名称不匹配时回到
第一页；显式空字符串仍是合法页面名称。删除键或清空变量表会恢复缺失变量的回退。
建议在 Startup 或 `Update` 写入，插件在构建前同步配置。

现有控制器保留选中页；同步、嵌套、分帧构建中的新组件，在各自实际构建时读取
最新变量。尚未完成的构建不会把请求帧的变量冻结到最终首页。显式的
`GuiControllers` 组件可以覆盖导出的首页选择。`--smoke-package-vars` 验证
首帧 Bevy 布局、齿轮状态、变量移除后的新界面和真实按钮输入。

按钮的全局默认音效通过 `GuiConfig.button` 配置：

```rust,ignore
fn configure_audio(mut config: ResMut<GuiConfig>) {
    config.button.sound = Some("audio/click.wav".into());
    config.button.sound_volume_scale = 0.5;
}
```

新按钮在构造时捕获默认值；修改配置不会覆盖已有按钮的设置。资源扩展的音效为
`null` 或空串时继承全局音效，非空时覆盖；实例的空串则显式静音。资源扩展始终
覆盖其音量字段，因此导出按钮通常沿用资源音量；单个按钮可通过
`GuiButtonSettings.sound_volume_scale` 修改。全局音量默认值用于尚无扩展数据的按钮。
分帧构建中的按钮也在各自实际创建时读取默认值，已经构建的子按钮保持原有设置。

`ui://` 音效按声音所属包的资产目录解析。普通音频路径直接交给 `AssetServer`，
例如 `audio/click.wav` 表示 assets 根目录下的公共音效，不会再拼接控件包的目录。
点击后即使控件在同帧销毁，已入队的音效仍会播放。播放音量夹到 0..1，NaN 按 0
处理；一次性播放实体在结束后自动回收。`--smoke-audio` 验证真实解码、音频 sink、
音量、回收及静音；不进行音频波形的原版逐样本对比。

下拉框的默认可见行数对应原版 `UIConfig.defaultComboBoxVisibleItemCount`：

```rust,ignore
fn configure_combo_boxes(mut config: ResMut<GuiConfig>) {
    config.combo_box.visible_item_count = 6;
}
```

默认值为 10。普通控件、包资源和分帧构建都在各个下拉框实际创建时读取配置；
之后更改全局值不会改动已创建的下拉框。FUI 实例导出的正数行数优先，零和负数
保留构造时的默认值。单个控件仍可通过 `GuiComboBoxState.visible_item_count` 直接修改，
下次展开时按该行数计算弹层高度。

全局滚动默认值通过 `GuiConfig` Bevy 资源配置；scroll pane 导出项若保留默认值，
会使用 `GuiConfig.scroll` 中的滚动条显示、触摸滚动、回弹、滚轮步长、减速率、
分页阈值和虚拟列表项吸附阈值；减速率默认 `0.967`，虚拟列表吸附阈值默认 `0.1`。
导出包显式设置的显示方式及触摸/回弹开关优先。配置在创建时捕获，修改资源影响
后续创建的界面，已有界面保持当前设置。

Windows MSVC 示例构建自动使用 8 KiB PDB 页，容纳完整 Bevy 调试符号，避免默认页容量
触发 `LNK1318 LIMIT`；其他目标保持原有链接配置。

Transition 演示播放期间可用 **Space** 暂停/恢复，**↑/↓** 在 0.25×～4× 之间
调整速度，**R** 从反向时间轴的起点重新播放。六个示例使用生成绑定，播放状态存放于
各自视图实体，标签和完成通知由实体 observer 接收；快捷键读取当前播放快照，
程序修改过暂停或速度后仍能正确切换。完成通知按播放轮次检查，旧动画的事件不会
关闭替换后的示例。PowerUp 的数字变化按原版由标签启动独立的 0.3 秒线性补间，
不受主动画暂停或速度调整影响，完成后停止写入文本。

应用可指定过渡的播放区间，时间单位为秒：

```rust,ignore
use fairygui_bevy::prelude::*;

// gui: GuiMut，owner: 已就绪的根拥有者或组件视图 Entity。
if let Some(mut transition) = gui.transition_mut(owner, "t0") {
    transition.play(TransitionPlayOptions {
        start_time: 0.5,
        end_time: Some(1.5),
        ..Default::default()
    });
}
```

起点之前的属性会直接还原，历史音效与起始标签会跳过；已完成补间的结束标签仍可触发。
正向跳转同时补偿序列帧。`end_time: None` 表示不截断，`reversed: true` 使用反向时间轴。

`GuiAnimations` 系统参数提供 `sync_status(target, source)`，对应原版 `GMovieClip.syncStatus`。
它复制当前帧、帧内时间、往返方向与循环延迟状态，保留目标自己的 Playing、速度、
分段配置和完成状态。支持已就绪的序列帧及含序列帧的 Loader，参数可使用控件视图或当前根拥有者；
目标帧数较少时夹到其末帧。无效或等待中的对象返回 `false`，不会保留重试请求。
调用前会消费两端尚未应用的 `GuiAnimationState` 修改及播放操作；播放器立即更新，
快照和纹理在 Sync 更新。Loader 尚未应用的 `GuiIcon` URL 修改也会使旧播放器不可用。
与 `GuiMut` 或可变播放属性、图标、根/窗口配置查询一起使用时通过 `ParamSet` 分别借用。
独占系统可调用 `world.gui_sync_animation_status(target, source)`。
示例 `cargo run -p fairygui-demo --example movie_sync` 中按空格同步两个目标；
运行中的目标继续与源保持同相位，暂停目标保留自己的暂停状态与速度。

序列帧和 Loader 的播放属性直接修改 `GuiAnimationState`：

```rust,ignore
fn pause_at_frame(mut animations: Query<&mut GuiAnimationState>, movie: Entity) {
    if let Ok(mut animation) = animations.get_mut(movie) {
        animation.playing = false;
        animation.frame = 3;
        animation.time_scale = 2.0;
    }
}
```

Update 中的暂停在本帧动画推进前生效；只修改速度或播放开关会保留当前帧及其计时。
未编辑的字段跟随播放器、控制器和过渡变化，连续播放不会被旧快照反复跳回。
可在等待资产的根拥有者上挂载 `GuiAnimationState::new(false, 3, 2.0)` 设置初始属性；
其默认值为播放开启、第 0 帧、1 倍速度。`frame_count()` 和 `is_ended()` 保持只读。
Loader 的 URL 改变后，旧播放器的帧数和结束状态不会用于新 URL。

分段播放、时间补偿和回到开头等操作通过 `GuiMut` 调用：

```rust,ignore
gui_edit.edit(movie, |object: &mut GuiObjectMut| object.set_animation_play_settings(GuiAnimationPlaySettings { start: 1, end: 3, times: 2, end_at: 2 }));
commands.entity(movie).observe(|event: On<GuiAnimationComplete>, gui: GuiQuery| {
    let state = gui.animation(event.entity).unwrap();
    assert!(state.is_ended());
});
```

`set_animation_playing`、`set_animation_frame`、`set_animation_time_scale`、
`set_animation_play_settings`、`advance_animation` 和 `rewind_animation` 在 Sync 同帧
更新播放器、纹理及 `GuiAnimationState`；可在 `AfterLayout` 中继续调用方法，不会重复
推进帧时间。`gui.animation(entity)` 同时接受根拥有者与控件视图，提供当前帧、帧数、
播放开关、速度和结束标志，未变化时保留组件变更标记。静态或未就绪 Loader 的帧数为 0。

`end/end_at` 为 `-1` 时使用末帧，`times <= 0` 无限循环。配置不改变 Playing 或速度；
到达结束帧后，下一次满足帧计时条件的更新定位到 `end_at`，在 Sync 刷新最终快照后
向控件视图实体发送一次 `GuiAnimationComplete { entity }`，也可用 `MessageReader`
读取。完成保留 Playing 开关；`rewind_animation` 只重置位置和计时，重新配置播放才会
清除已结束状态。新播放、资源替换或销毁会取消尚未发布的旧完成通知。
`advance_animation(seconds)` 按原版 DeltaTime 补偿帧数，不受 Playing 和速度影响。
负数或非有限时长/速度、非法播放区间会忽略，帧号按资源范围夹取。

过渡通过 `GuiMut::transition_mut(owner, "t0")` 按名称直接编辑，拥有者和目标均使用
ECS 实体，无需提取原生对象 ID。等待资产、模板已更换的根拥有者或不存在的动画
返回 `None`；编辑立即修改播放器，`GuiTransitions` 和渲染属性在同步阶段刷新。

```rust,ignore
if let Some(mut transition) = gui.transition_mut(owner, "t0") {
    transition.set_value("move", TransitionEditValue::Pair { x: 120., y: 40. })?;
    transition.set_duration("move", 0.5)?;
    transition.set_target("move", Some(child))?;
    transition.set_hook("move", Some(42))?;
    let start_time = transition.label_time("move").unwrap();
    transition.play(TransitionPlayOptions { start_time, ..Default::default() });
    transition.set_paused(true);
    transition.set_time_scale(2.);
    transition.set_paused(false); // 继续当前播放，不会重新开始。
}
```

`set_target` 只接受所属组件及其直接子对象，`None` 恢复为组件自身；未就绪、
已失效或位于其他层级的目标返回 `TransitionEditError::InvalidTarget`，保留原绑定。
`set_value` 更新所有匹配起点/终点，`set_duration` 修改同名起点的补间时长，
不重算导出的总时长；已创建的补间数值留到下一轮生效，未触发的离散动作读取新值。
`set_hook` 只绑定第一个匹配项，通过视图实体的 `GuiTransitionCallback` 返回编号；
`clear_hooks` 清除这些用户绑定，原有 `GuiTransitionHook` 标签消息继续发布。
`stop(complete, process_callback)` 可选择应用终值和发布完成回调；
`change_play_times` 可修改当前剩余轮数而不重新播放。过渡的 `times=0` 只播一轮，
负数无限循环，与序列帧的循环计数规则不同。

`set_auto_play(true)` 配置进入舞台时自动播放（默认无限循环、无延迟），
`set_auto_play_with_options(true, times, delay)` 可指定次数和延迟。同一开关值不会
覆盖原配置；在舞台上关闭自动播放不会中断当前播放。
`gui.transition(owner, "t0")` 返回的只读快照提供 `auto_play()`、`auto_play_times()`
和 `auto_play_delay()`。`--smoke-transition-edit` 在实际窗口验证标签编辑、实体目标、
渲染位置、暂停恢复和自动播放配置。

仓库内已放了一份取自官方示例工程的资源，开箱即可运行：示例默认加载
**`MainMenu.fui`**，从主菜单点击条目切换演示界面。仓库随附的 `Chat` 演示带一条
纵向滚动条，可以直接看到滚动条的实例化与联动（拖动滑块、点击箭头与轨道、滚动时
出现并在停止后淡出）；`Bag` 则用于查看序列帧。若要更换启动界面，请修改
`crates/fairygui-demo/src/main.rs` 中 `boot_menu` 使用的生成类型，
并在 `build.rs` 中配置相应的资源包。

滚动条保持在视口边缘，不计入列表行索引、布局或回收；业务访问列表项请使用
`list_items` / `list_item_at` / `list_item_index`。详见
[列表与滚动条](docs/list-scrollbars.md)。`--smoke-list-bars` 可运行 Chat 滚动条的窗口回归。
箭头和轨道在按下时立即滚动，松开不重复；轨道方向按指针相对滑块的局部位置判断。
滚轮支持启用开关、自定义步长、页模式和嵌套冒泡；行式输入按原版取方向与双倍步长，
像素式输入保留平滑移动，详见 [滚轮输入](docs/scroll-wheel.md)。
分页控制器支持导出绑定、双向联动、运行时绑定/解绑与当前页命令；初始页在列表和
视口就绪后应用。`--smoke-scroll-pages` 使用 BagWin 的真实分页列表验证，详见
[分页控制器](docs/scroll-pages.md)。
原版滚动命令还支持按方向和尾页计算分页吸附，以及普通组件/非虚拟列表的子项吸附；
使用 `set_scroll_pos_animated` 进入对齐路径，原有 `set_scroll_pos` 保留原始位置语义。
详见 [滚动对齐](docs/scroll-alignment.md)。
内容拖拽支持原版速度采样、释放惯性、分页限制、条目吸附和双向回弹；Bevy 保留
逻辑边界并绘制越界内容。时序参数与验证范围见 [拖拽与释放](docs/scroll-motion.md)。
下拉/上拉刷新会创建导出的页头/页脚，分别发布 `GuiPullDownRelease` 与
`GuiPullUpRelease`，支持响应期间锁定和
解锁回弹；`--smoke-pull-refresh` 验证完整示例流程，详见 [下拉刷新](docs/pull-refresh.md)。

解析器自带命令行工具，可脱离渲染查看包结构：

```bash
cargo run -p fairygui-core --bin dump_fui -- crates/fairygui-core/tests/fixtures/MainMenu.fui --items
```

## 能力矩阵

### 已实现

| 模块 | 内容 |
| --- | --- |
| 包解析 | 六块索引表、zlib 压缩、分支与高清替代资源、字符串表两段式编码、自定义字符串 |
| 资源 | 图集切片映射、位图字体、序列帧、像素级命中数据 |
| 对象模型 | 竞技场 + 稳定句柄、对象树、脏标记增量同步、事件队列与冒泡 |
| 容器 | 递归构建对象树、控制器、关联、整体属性、过渡表 |
| 控件 | 图片、静态文本、输入框、矢量图形、分组、装载器、序列帧、按钮、标签、进度条、滑动条、列表、树、下拉框、滚动条 |
| 状态驱动 | 控制器（构建完成后执行首屏动作；动作同时匹配来源页与目标页 ID；跨对象切页按导出实例 ID 与页面 ID 查找，支持 `~1` 序号转发 / `~2` 名称转发；过渡支持启动延迟、离页取消/完成补间，再次触发时保留播放进度；连锁切页防重入）、10 种齿轮（坐标、尺寸与外观支持缓动、延迟与重复目标保留进度；颜色与动画按官方行为立即应用；显示齿轮与显式可见性分开，支持补间显示锁、Display2 的 AND/OR 条件与分组显隐传播）；运行时属性按原版 setter 回写当前页，支持默认快照、未选中页独立存储、逐对象锁和换父节点后保留绑定，详见 [齿轮状态](docs/gear-state.md) |
| 布局 | 关联（父节点与兄弟对象两种目标）、列表四种布局与分页、树的分层缩进；列表项会套用标题、图标与指定的控制器页面；分组移动同步到同级成员（含嵌套组与隐藏成员），组透明度按官方规则赋值给成员；装载器支持六种填充方式、水平/垂直对齐、只缩小与自动尺寸 |
| 滚动 | 方向约束、边界收拢、惯性衰减、越界回弹、拖拽与速度继承、滚轮；支持按对象/矩形/列表项滚入视口、点击自动滚入、页对齐与 0.5 秒缓动，内容/滚动条/虚拟范围按显示位置同步，详见 [滚入视口](docs/scroll-to-view.md)；滚动条按资源地址实例化、贴合容器边缘摆放、滑块随滚动位置与内容比例伸缩，滑块可拖动、箭头与轨道可点击，启用 display_in_demand 时内容放得下会隐藏整条，视口放不下箭头时也隐藏（「不显示」则不创建）；Auto 条按轴独立受拖动/动画与滑块按住状态控制，停止后延迟 0.5 秒再以 QuadOut 淡出，隐藏时 alpha 恢复为 1，详见 [显隐生命周期](docs/scrollbar-visibility.md) |
| 动画 | 过渡（逐项补间、重复/往返、跨循环剩余时间、导出运动路径、百分比坐标与容器自身的相对位移；支持同组件与子组件的嵌套调用、多层嵌套、等待子过渡完成、停止标记和停止传播；起点/终点标签通过 `GuiTransitionHook` 通知，`endLabel` 不改变时间轴；动作项含位移/尺寸/缩放/旋转/透明度/颜色/文本/图标/可见性/轴心/斜切、抖动、颜色滤镜、序列帧播放与音效入队），可选择完成或保留当前属性值来停止，抖动和显示锁会清理；通用补间支持重复/往复/取整/暂停/路径，提供 31 种缓动与四种路径曲线 |
| 交互 | 按钮状态页、Common/Check/Radio 点击、关联控制器双向切页、选中标题/图标与单选组深度调整（`autoRadioGroupDepth`）；列表单选/多选（Ctrl 切换、Shift 范围与单击多选）、选中按钮外观、父选择控制器双向联动与行点击消息，详见 [列表选择](docs/list-selection.md)；进度条与滑动条取值（含按坐标反推）、树的展开折叠与「展开到指定节点」；下拉框在按下时展开，填充标题/值/图标、对齐宽度并自动上下定位；选择或重选发出状态变化并收起；普通弹窗、菜单与下拉框共用按下关闭栈，关闭保留完整内容和实体 |
| 文本 | 位图字体按本包名称或跨包 `ui://` 地址解析，支持运行时与普通/富文本后端切换、迟到字体资源重试及独立 UBB/HTML 开关；切换保留对象、实体和应用子节点。使用原版字号缩放、逐字步进取整、换行/对齐/缩小/省略号、逻辑像素自动尺寸与裁剪字形偏移（按 tint 标记保留彩色纹理）；文本/字号/尺寸变化时从所属包重排。普通字体支持系统字体族/候选列表及外部 TTF/OTF 异步加载，加载期间回退，迟到资源切换保留输入组件，详见 [普通字体](docs/raster-fonts.md)。支持普通文本 UBB 样式；普通位图字段已按原版行几何绘制下划线，`set_object_underline` 支持普通/位图后端动态切换；位图 UBB 已接入跨样式段换行、独立字号/颜色、下划线/删除线、内联图片与链接命中，详见 [位图富文本](docs/bitmap-rich-text.md)。支持跨包及外部静态内联图片与链接点击消息；内联包资源的 ID/名称 URL 统一使用已注册副本，绘制与测量保持一致，迟到注册和资源恢复会自动重排；外部图片通过 AssetServer 异步加载，按独立显式轴/自然尺寸回填并重排，失败时隐藏并保留显式占位；富文本内容变化时重建专属段落和图片，保留对象子树；图片跟随文本的可见性、层级、变换、归池与销毁。位图排版范围见 [说明](docs/bitmap-text.md) |
| 运行时 | 对象池、多包注册表（三键索引 / 分支 / 全局变量 / `ui://` 地址解析）、编辑器 XML 多语言翻译表（构建期应用与分帧语言快照）、分帧构建 |
| 根节点与窗口 | 内容层与弹窗层、模态阻挡与「输入只交给最上层模态窗口及其上方弹层」、层内顺序调整；窗口按条目创建、自动居中、显示隐藏切换、点击置顶、标题栏拖拽移动、关闭按钮联动、模态等待面板（带命令编号，多个并存请求互不干扰） |
| 渲染 | 绝对定位、图集子区域、九宫格与平铺、裁剪、轴心与旋转缩放、横纵与 90°/180°/360° 径向填充遮罩、着色与不透明度、图片翻转；矩形、圆角矩形、圆、多边形与正多边形均使用 UI 材质绘制填充与描边；透明度沿子树累积，容器变淡会带着子对象一起变淡 |
| 输入 | 悬停 / 鼠标移动 / 左键与右键按下、抬起和点击 / 按住拖动及拖动结束 / 多点触控与独立触摸捕获、触摸点击和拖动 / 滚轮、事件冒泡、像素级命中、按钮状态联动、列表选中、树的点击展开、标为不可点击的对象不响应、命中区域可指定为「某个子对象」或「某条目的像素数据」；指针拖拽：拖动滚动条滑块、拖动滑动条取值、拖动滚动容器内容（松手后按速度继续滑行）、拖动窗口标题栏移动窗口；拖拽与放置：跟手图标随指针移动，成功放置时在命中对象及其逻辑祖先收到带来源、业务数据和触摸 ID 的 `Drop` 事件 |
| 输入框编辑 | 普通输入框已接入 restrict 字符限制、UTF-16 长度预算及单行/多行模式；输入、粘贴和 IME 提交共用规则，预编辑保留，异步粘贴保持队列顺序；程序赋值绕过字符/长度限制。支持提示文字（普通/位图字体）、独立提示色和只读选择/复制；提示不进入模型或编辑缓冲。密码字段按 UTF-16 单元显示 ●，普通输入保留真实编辑值并映射遮罩点击、选择和 IME 几何，支持运行时开关。详见 [输入框编辑](docs/text-input.md) |
| 输入框焦点与事件 | 普通输入框通过 FairyGUI 命中/模态规则取得焦点，接收 Bevy KeyboardInput 和 IME 消息；逻辑键名随 KEY_DOWN / KEY_UP 事件沿 FairyGUI 对象树冒泡；支持运行时焦点请求、键盘输入仲裁、只读/窗口失焦清理与 IME 候选位置。GuiTextInput 提供目标级 INPUT / ENTER / CHANGE / FOCUS / BLUR 通知，Enter 可在 Update 阶段取消默认结束 |
| 文本描边 | 普通字体使用实际排版字形的矢量轮廓描边，支持字段宽度/颜色、UBB/HTML 分段覆盖、运行时更新、普通输入/密码/提示文字、DPI 与输入滚动裁剪；描边和填充预合成后应用对象透明度，支持样式 alpha、本地滤镜与纹理复用；描边不改变文字布局，位图字体保持原版图片字形路径。透明叠加等边界见 [描边说明](docs/text-stroke.md) |
| 生命周期 | 舞台连接状态独立于显式可见性；进入舞台按自动播放配置启动，离开时按导出选项保留当前值停止/完成后停止/继续运行；界面撤下后保留并隐藏实体、再次挂载复用；逻辑父节点同步到 Bevy 层级；销毁回收整棵子树与映射；对象池、分帧构建的失败隔离、动态新增子对象的实体同步（父实体未就绪时延后）；窗口隐藏保留对象，重新显示与关闭分别执行挂载和销毁 |
| 声音 | 过渡与控件排队的音效由使用方取走并交给音频后端播放；自动播放走 Bevy 音频系统（一次性实体、放完回收），按声音所属包解析目录，音量夹在 0~1；显式启用 WAV/MP3 解码以支持官方示例资源 |
| 工具 | 包内文件名到资产路径的解析、`ui://` 地址的生成与反查、**多包注册表与跨包地址解析**（创建同步/异步根时自动登记包；`register_package` 返回尚未加载的依赖名）、根容器整体缩放 |

### 已知差异与限制

| 特性 | 现状 |
| --- | --- |
| 骨骼动画 | 不支持。3D 装载器会给出告警并降级为普通容器 |
| 分帧构建粒度 | `GuiView::with_build_budget(n)` 按对象数分帧，子组件先完成再交给父组件；包含内联叶对象、跨包引用、分支和导出的列表/树数据项，嵌套项复用独立 FIFO 池，支持进度查询、预算修改及取消回收。单个容器的绑定、动态 Loader 内容、列表排版/滚动条准备和视图生成仍集中完成，数量预算不等同于固定帧耗时 |
| 图片填充遮罩 | 横向、纵向与 90°/180°/360° 径向已接入 UI 材质，按原版起点、方向与进度裁剪纹理，保留布局尺寸；支持 Image、Loader 图片与序列帧内容。进度条使用填充模式时更新 `fillAmount`，不缩小图片。详见 [图片填充](docs/image-fill.md) |
| 颜色滤镜 | 图片、文字、位图字形、内联图片、Loader 内容与图形使用统一离屏路径，在子树合成后应用亮度、对比度、饱和度与色相矩阵；支持嵌套滤镜、显式恒等滤镜隔离与组透明度，保留填充遮罩和九宫格几何。无渲染器时保留本地投影回退。详见 [颜色滤镜](docs/color-filters.md) 与 [离屏合成](docs/compositing.md) |
| 混合模式 | 接入 Normal、Add、Multiply、Screen、Erase、Mask，支持父级继承、显式 Normal 覆盖与 reset；滤镜边界将混合和累积透明度转移到合成结果。Screen 遵循所查 Laya 版本的加法因子；其余枚举和边界限制见 [离屏合成](docs/compositing.md) |
| 九宫格平铺 | 已按 FairyGUI-Laya 链路接入 Image 和跨包 Loader，支持边缘/中心平铺、尾块裁剪、窄目标的按轴边框压缩、裁剪切片 UV、翻转及填充遮罩。原版把非零 `tileGridIndice` 转为统一平铺开关，并非九个格子的独立位。通过同一 UI 材质绘制，无需额外九个节点。详见 [九宫格绘制](docs/nine-grid.md) |
| 列表虚拟化的项管理 | 五种非循环布局已接入可见行自动构建、同步 renderer/provider、尺寸缓存、按方向复用与 FIFO 池；离屏选择和定位使用逻辑索引，Bevy 保留池内实体并在滚动/改尺寸后自动刷新。VirtualList 使用 1000 条数据，原始视口通常只需 5 个行对象。循环列表支持原版允许的单列、单行和分页布局，使用六倍内部记录，并在命令、滚轮/箭头、拖拽与缓动期间重定位和映射索引；LoopList 已接入五张图片、中心放大和索引文字。原有手工范围/回收/通知 API 保留。详见 [虚拟列表](docs/virtual-lists.md)和[循环列表](docs/loop-lists.md) |
| 图形控件 | `GuiGraph` 接入动态形状、线条、颜色、圆角、顶点与距离系数；全部通过 `UiMaterial` 绘制。矩形保留内缩填充、透明描边与重叠混合，圆保留线宽内缩、带符号半径与随缩放变化的原版路径，圆角矩形使用原版 DrawPath 路径、Earcut 填充和居中描边，不压缩大圆角；多边形支持凹轮廓、原版折角描边和轮廓命中。描边不影响布局尺寸和子节点原点，普通图形与遮罩共用命中策略。半透明填充同步原版对象 alpha 与外观齿轮的副作用；原版逐像素覆盖与抗锯齿尚未完全复刻。详见 [图形绘制](docs/polygon-rendering.md) |
| 对象关联 | 支持父节点和兄弟目标，目标移动时同步对齐与扩展边；比例关系按目标尺寸比率缩放位置、尺寸与扩展边，非比例关系按尺寸增量应用；目标锚点参与兄弟关系计算，并在循环关系中阻止重入 |
| 文本自动尺寸 | Both/Height 文本默认在原生布局与视图生成前同步测量，普通字体使用与渲染一致的窗口/DPI/UiScale 倍率，位图字体复用原生测量器；文字修改、空文本和迟到资源在本帧更新关联布局，字体未就绪时保留当前尺寸并重试。静态普通文字以实际字形探针、行内最高内容、下划线预留像素和行距计算高度，混合字号与图片按行居中；测量、Shrink/Ellipsis 与绘制共享行布局，Fixed/Shrink/Ellipsis 保留外框；普通文字的断行差异见下一项 |
| 文本换行的完整规则 | 普通与 UBB 位图文本已按 Laya 3.3 的命令、单词边界、标点回退与 UTF-16 字形测量处理；UBB 支持跨样式段移词和图片占位。静态普通/富文本已接入原版命令级单词边界、20 个 UTF-16 单元回看、标点回退、跨样式移词、图片容差和逐段位置取整；保留空链接、相邻链接的起止命令，测量、缩小、省略与显示共享断行。仅含空链接的自动尺寸文本保留零宽度与原版行高，非正尺寸链接区域不参与命中。字形宽度与形状仍由 Bevy/Parley 提供，浏览器逐像素文字覆盖及完整 Unicode 排版尚未覆盖 |
| 富文本排版与链接 | UBB 与 HTML 采用原版转换/样式栈，支持实体、相对字号、嵌套/错配标签及默认链接下划线；RichText 关闭 UBB 后保留 HTML。粗细、斜体、下划线与删除线已映射到 Bevy，实际字形取决于字体支持；内联图片用 Bevy `InlineBox` 按原始画布和左右留白参与测量、换行，裁剪切片保留偏移并在本帧布局后定位；包内 MovieClip 地址会在普通和位图富文本中按舞台生命周期播放；静态普通/富文本按字体探针和原版行规则同步高度、基线、混合字号、图片与装饰线；字体像素覆盖取决于 Bevy/Swash，输入框继续使用编辑后端的几何；静态文字装饰线按原版中心和线宽绘制，删除线在绘制时向两端各延伸 4 个逻辑像素，布局和命中宽度保持不变；图片链接覆盖所在行的完整高度，UBB 链接按实测文字段命中并原样携带地址，发布 `GuiLink` 和冒泡的 `EventKind::Link`；外部静态图片已接入两种文本后端，详见 [外部内联图片](docs/external-inline-images.md)；HTML 表单对象仍未接入，详见 [标记解析](docs/markup.md) |
| 文本描边的剩余边界 | 普通矢量文字已支持描边/填充预合成及透明度；原版浏览器字形像素、整串/逐字缓存边界、彩色字体描边和完整文本/容器离屏合成仍待对齐。详见 [描边说明](docs/text-stroke.md) |
| 按钮的附加效果 | 选中状态与控制器页已联动，点击改变选择时投递一次 `StateChanged`；`downEffect` 已接入按下缩放与非文本直接子控件压色；松开恢复原尺度或白色，按住移出保持效果；`linkedPopup` 支持运行时绑定的对象/窗口，在按下时切换，普通弹层支持栈、外部按下关闭和保留视图重用；`fire_button_click` 接入原版内部点击逻辑及 Common 按钮 100/200 ms 反馈，不派发普通 `Click`，详见 [按钮交互](docs/button-interaction.md) |
| 装载器的扩展内容 | 图片与序列帧使用独立内容节点；`ui://` 组件内容支持跨包资源、嵌套 Loader、缩放或 `useResize` 重排、按钮输入与过渡生命周期。已接入可配置失败提示图、FIFO 对象复用、加载状态查询和显式重试；切换 URL 清理旧内容。详见 [Loader 组件与加载状态](docs/loader-components.md) |
| 置灰 | 叶对象的离屏结果使用 Laya 灰度矩阵；置灰暂时覆盖本地滤镜，取消后恢复。文字默认前景使用 `#AAAAAA`。组件优先切换 `grayed` 控制器，否则向子对象赋值；按钮优先使用禁用状态页。支持导出实例初始化、首次 false、重复赋值与换父节点语义，详见 [组件置灰](docs/grayed-state.md) 与 [离屏合成](docs/compositing.md) |

部分不支持的子特性通过 `tracing` 输出提示；完整限制以此表及各专题文档为准。

GImage 的填充、翻转和颜色修改保留创建时的图集与裁切区域，不会因同 ID 包的其他副本而重新选取资源。
`--smoke-image-flip` 同时验证自定义裁切区域在填充和显示属性变更后保持不变。

## 测试

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```

核心层的解析测试使用**官方示例工程导出的真实 `.fui` 文件**作为夹具
（`crates/fairygui-core/tests/fixtures/`，MIT 许可，来源见该目录 `README.md`），
覆盖包结构、对象树、控制器、齿轮、关联、列表、滚动、过渡、进度条等链路。

## License

MIT
