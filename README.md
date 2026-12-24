## RustedRec
这是一份重写的Rained渲染引擎！经过几个月的努力我还是把渲染部分弄好啦！

暂时是没有用户界面的，只有一份cli，也许以后会扩展成一整个Leditor呢

这个项目不会自带需要的data资源，不过这个项目可以通过cli方式下载。

在前期我还是在审阅大模型的代码，但是后面有众多的Tile渲染逻辑与Effect渲染逻辑，我没有办法兼顾的过来，我只能尽量的在架构上对这个项目负责QwQ

本项目由DeepSeek1214模型辅助开发。

感谢Rained作者 [pkHead](https://github.com/pkhead) 对项目Rained的贡献！

>>使用方法：

* --help
查询使用RustedRec的方法
* --render <渲染关卡txt文件路径> [-o 输出路径]：
渲染一个关卡。输出路径可选，产物包括所有相机的渲染图与一份txt，与Rained一致
* --downloaddata 
从github下载需要的前置资源。
https://github.com/SlimeCubed/Drizzle.Data/archive/refs/heads/community.zip
默认下载到与exe平级的目录当中
* --setdata <data文件夹路径>
设置data与asset文件夹母路径
如果下载好了Rained，可以直接将路径设为Rained所在路径，可以正常使用

>> Q&A

Q: 这个渲染有什么新的地方吗
A: 其实没有。绝大部分都是在复刻渲染引擎。
...不过渲染时间变为了Rained渲染的3/4！其实不是我优化做的很好，其实是Rained优化做的比较差（致歉）
官方渲染引擎使用的是一个上个世纪已经被抛弃的语言Lingo，而Rained其实没有重写过渲染引擎，而是采用了特殊的翻译方式将Lingo翻译成C#。
所以我艰难的将一份上个世纪的编程语言翻译成了Rust...!所以，我至少提高了代码可读性
虽然说是用Rust编写的，但是速度并不是很快，以后可能会进一步优化速度（？）
是的因为是用Rust语言写的所以取名为RustedRec，以防你不知道这是观望者地图Rusty Wreck的谐音。

Q: 以后会有持续开发计划吗？
A: 有个想法是开发成一个完整的Leditor，并且活跃添加新的功能
最初的设想是发展成一个完整的可以导出一整个区域的Leditor，降低一下区域制作的门槛，不过也说不定！

Q: 还有什么存在的问题吗?
A: 我希望能够将一个房间的渲染下降到秒级，但是的确是图片操作真的很多，我不确定能否下降到这个量级。
不过现在优化的空间还有很多，比如现在所有的图片操作都是在CPU上渲染的，而不是在GPU上。一部分Effect还可以作为Shader优化。而且很多地方还在沿用copy_image这种笨方法去复制图片。
目前有一个特殊的Effect——Mushroom Colonies——由于资源图片的缺失，虽然有完整的代码，但是没有办法使用。实际上，Rained直接删去了这个Effect，如果存在资源图片务必通知我！


