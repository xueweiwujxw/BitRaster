"""Regenerate the embedded Chinese UI glyphs from the regular Noto collection."""
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools import subset
font=TTFont("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",fontNumber=2,recalcTimestamp=False)
print(font['name'].getDebugName(0))
chars=set(''.join(f.read_text() for folder in ['src','assets','samples'] for f in Path(folder).glob('*') if f.suffix in ['.rs','.txt','.brfields','.brproj']))
chars.update("简体中文用户名采集数据包固件收发测试目录图片桌面下载文档视频音频最近访问盘新建文件夹本地网络移动驱动器程序开发名称空格")
opt=subset.Options()
opt.layout_features=[]
opt.hinting=False
sub=subset.Subsetter(options=opt)
sub.populate(unicodes=[ord(c) for c in chars if ord(c)>255])
sub.subset(font)
for n in font["name"].names:
 if n.nameID in (1,3,4,6,16):
  n.string='BitRasterSC'.encode(n.getEncoding())
font["CFF "].cff.fontNames=["BitRasterSC"]
font.save('assets/ui.otf')
