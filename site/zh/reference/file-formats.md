# 文件格式

## 原生 Hissabeth JSON

原生 JSON 是完整项目格式，保留：

- 项目名称、备注和面。
- 波长、视场、权重和颜色。
- 视场类型、光瞳定义和光瞳映射。
- 物距和端点面。
- 温度、压强和自定义玻璃。
- 多重结构和活动结构。
- 自由空间实验台。

用 `project_save_as` 或 **保存** 写入。智能体需要查看或转换项目时，用
`project_export` 导出文本。

## Geopter JSON

Geopter JSON 是序列交换格式。Hissabeth 可以导入和导出符合共同表示的系统。没有
Geopter 对应功能的内容不会被悄悄近似。

## ZMX

ZMX 交换覆盖 Zemax OpticStudio 序列文件的一个明确子集：

- 单位：`UNIT MM`。
- 面型：STANDARD、EVENASPH、ODDASPHE、TOROIDAL、ZERNFRIN。
- 口径：圆形 CLAP。
- 玻璃：玻璃库、MODEL、MIRROR。
- 口径与视场关键字：FLD、WAVM、ENPD、FNUM、OBNA。
- 渐晕：对称 VCX/VCY。
- 温度与压强：TEM、PRES。

会改变光学模型但不受支持的构造会产生明确错误。实验台仅存在于原生格式。

## AGF 玻璃库

`catalog_import` 读取 AGF 文本并保存为项目玻璃库。导入库随项目保存；厂商玻璃库
在桌面中单独安装，不随应用分发。

## 约定

| 量             | 单位   |
| -------------- | ------ |
| 序列长度和半径 | 毫米   |
| 波长           | 纳米   |
| 实验台台面坐标 | 毫米   |
| 角度和倾角     | 度     |
| 温度           | 摄氏度 |
| 压强           | 帕斯卡 |

工具模式声明每个数值字段的单位。把原生数值传回引擎时不要再做一次换算。
