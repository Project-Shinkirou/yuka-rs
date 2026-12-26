import ctypes as c
import json
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(Path(sys.argv[1]).resolve()/"tools/core-ci"))
from core_runtime import validate_runtime

target=sys.argv[3] if len(sys.argv)>3 else "x86_64-pc-windows-msvc"
runtime=json.loads((root/".shinki/runtime.json").read_text())
validate_runtime(dict(runtime,target=target),target,{target})
print("runtime v2 ok")
if len(sys.argv)>2 and sys.argv[2] != "--target":
    class Api(c.Structure):
        _fields_=[("size",c.c_uint32),("version",c.c_uint32),("layout",c.c_uint64),("callbacks",c.c_void_p*7)]
    lib=c.CDLL(str(Path(sys.argv[2]).resolve()))
    query=lib.shinki_emu_query
    query.argtypes=[c.c_uint32,c.POINTER(c.POINTER(Api))]
    query.restype=c.c_int32
    api=c.POINTER(Api)()
    assert query(4,c.byref(api))==0
    assert api.contents.size == c.sizeof(Api) and api.contents.version==4 and api.contents.layout==0x53484b4900040002
    assert all(api.contents.callbacks)
    assert query(3,c.byref(api))!=0 and not api
    print("v4 layout2 query and v3 rejection ok")

    class Bytes(c.Structure):
        _fields_=[("data",c.c_void_p),("length",c.c_size_t)]
        def text(self):
            assert 0 < self.length < 256
            return c.string_at(self.data,self.length).decode()
    class Descriptor(c.Structure):
        _fields_=[("size",c.c_uint32),("version",c.c_uint32),
            ("family",Bytes),("plugin",Bytes),("release",Bytes),("behavior",c.c_void_p),
            ("formats",c.POINTER(Bytes)),("count",c.c_size_t),("config",c.c_void_p),
            ("config_count",c.c_size_t),("display_name",Bytes),("family_name",Bytes),
            ("render",c.c_uint32*8)]
    assert query(4,c.byref(api))==0
    describe=c.CFUNCTYPE(c.c_int32,c.POINTER(Descriptor),c.c_void_p)(api.contents.callbacks[0])
    desc=Descriptor()
    assert describe(c.byref(desc),None)==0
    assert desc.size==c.sizeof(Descriptor) and desc.version==4
    assert desc.count==1 and desc.formats[0].text()=="yuka.yks001"
    assert runtime["implementations"]==[dict(plugin_id=desc.plugin.text(),family_id=desc.family.text())]
    assert desc.release.text()==json.loads((root/"shinki/web.json").read_text())["version"] and desc.display_name.text()==runtime["display_name"]
    print("descriptor matches runtime.json")
