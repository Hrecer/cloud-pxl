# 文件格式

本文记录对外稳定性较高的数据格式与限制。实现位置：`.cpxl` 与 PNG 文档读写见 `crates/app/src/document_core.rs`，合成规则见 `crates/compose`，调色板文本解析见 `src/lib/persist.ts`。

## `.cpxl` 工程文件

UTF-8 编码的 JSON 对象，用于保存多图层作品。保存时使用原子写替换目标文件。

```json
{
  "format": "cloud-pxl-project",
  "version": 1,
  "width": 64,
  "height": 64,
  "activeLayer": 0,
  "layers": [
    {
      "name": "图层 1",
      "opacity": 255,
      "visible": true,
      "blendMode": 0,
      "png": "<base64 编码的同尺寸 PNG>"
    }
  ]
}
```

字段约定：

| 字段 | 类型 | 含义 |
|---|---|---|
| `format` | string | 固定为 `cloud-pxl-project` |
| `version` | number | 当前为 `1`；加载时要求与程序支持的版本完全一致 |
| `width` / `height` | number | 画布尺寸，范围 1–4096 |
| `activeLayer` | number | 激活图层索引；加载时会钳制到有效范围 |
| `layers` | array | 至少包含 1 个图层；数组顺序即图层叠放顺序，索引 0 为最底层、末尾为最顶层 |
| `layers[].name` | string | 图层名称 |
| `layers[].opacity` | number | 0–255 |
| `layers[].visible` | boolean | 是否显示 |
| `layers[].blendMode` | number | `0` 正常、`1` 正片叠底、`2` 滤色、`3` 线性减淡(添加)、`4` 变暗、`5` 变亮 |
| `layers[].png` | string | base64 编码的 PNG，尺寸必须与画布一致 |

加载校验与限制：

- 文件大小不超过 256MB；`format` 与 `version` 不匹配时报“不兼容的 `.cpxl` 工程版本”并拒绝加载。
- 宽高必须在 1–4096 之间，`layers` 不能为空；任一层 PNG 解码失败、尺寸不一致或 base64 损坏都会拒绝加载。
- 读取按内容识别：PNG 魔数优先按 PNG 处理，否则首个非空白字符为 `{` 时按工程 JSON 解析。
- 工程保存全部图层（包含隐藏图层）的像素、尺寸与图层元数据；不保存撤销历史、选区、剪贴板、设置与壁纸。

保存规则：路径扩展名为 `.cpxl`（大小写不敏感）时写入工程格式，否则按 PNG 合成图写入。

## PNG

- **打开**：支持 `png` crate 可解码的常见 PNG（8/16 位、索引色、灰度、隔行、tRNS 透明）；文件不超过 256MB，宽高 1–4096。打开后作为单个图层加载，透明通道保留。
- **保存 / 导出**：始终输出 RGBA 8-bit PNG，尺寸等于画布尺寸；仅合成可见图层，按从底到顶的顺序应用各层不透明度与混合模式，隐藏图层不参与，未绘制区域为透明。合成算法与屏幕显示共用 `crates/compose`。
- 对已有 `.png` 路径执行智能保存且作品含多图层或特殊图层属性时，应用层会提示改为保存 `.cpxl` 工程或合并覆盖；另存为 `.png` 与独立的“导出 PNG”直接写合成结果，后者不改变当前工程文件路径。

## 调色板文本文件

调色板本体保存在 localStorage，导入/导出通过文本文件交换（文件对话框支持 `.txt`、`.pal`、`.gpl`，读取上限 1MB）。

**导出格式**：每行一个颜色，`R G B` 三个十进制整数（0–255），空格分隔，Windows 换行（CRLF）；最多 90 行；空色板拒绝导出。

**导入规则**：

- 支持 `R G B` 行（取值 0–255 的十进制整数；行内多余列忽略，兼容 GIMP Palette 名称列）与 `#RRGGBB` 行；
- 忽略空行、`#` 注释行（非 6 位十六进制颜色）以及 `GIMP Palette`、`Name:`、`Columns:` 头部行；
- 重复颜色去重；超过 90 色时截取前 90 色并标记截断；
- 格式无效或没有解析出任何颜色时导入失败，当前调色板保持不变。
