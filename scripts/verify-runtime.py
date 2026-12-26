"""Compile the mining kernel with the extracted platform package runtime."""
from contextlib import nullcontext
import ctypes as c
import os
from pathlib import Path
import sys

folder = Path(sys.argv[1]).resolve()
if os.name == "nt":
    os.environ["PATH"] = str(folder) + os.pathsep + os.environ["PATH"]
    assert (folder / "nvrtc-builtins64_135.dll").is_file()
    library_path = os.add_dll_directory(str(folder))
else:
    assert (folder / "lib/libnvrtc-builtins.so.13.5").is_file()
    library_path = nullcontext()
with library_path:
    dll = c.WinDLL(str(folder / "nvrtc.dll")) if os.name == "nt" else c.CDLL(str(folder / "lib/libnvrtc.so.13"))
    prog = c.c_void_p()
    kernel = Path("quantus/crates/engine-cuda/src/kernels/mining.cu").read_bytes()
    assert dll.nvrtcCreateProgram(c.byref(prog), kernel, b"mining.cu", 0, None, None) == 0
    try:
        opts = (c.c_char_p * 1)(b"--gpu-architecture=compute_86")
        status = dll.nvrtcCompileProgram(prog, 1, opts)
        if status:
            length = c.c_size_t()
            dll.nvrtcGetProgramLogSize(prog, c.byref(length))
            log = c.create_string_buffer(length.value)
            dll.nvrtcGetProgramLog(prog, log)
            raise RuntimeError(log.value.decode(errors="replace"))
        size = c.c_size_t()
        assert dll.nvrtcGetPTXSize(prog, c.byref(size)) == 0 and size.value > 1
        print(f"Mining kernel compiled to {size.value} bytes of PTX.")
    finally:
        dll.nvrtcDestroyProgram(c.byref(prog))
