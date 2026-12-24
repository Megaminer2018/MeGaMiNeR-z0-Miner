"""Compile the shipped mining kernel with the runtime DLLs in the extracted ZIP."""
import ctypes as c
import os
from pathlib import Path
import sys

folder = Path(sys.argv[1]).resolve()
# The launcher prepends its directory to PATH for nested loads made by NVRTC.
os.environ["PATH"] = str(folder) + os.pathsep + os.environ["PATH"]
assert (folder / "nvrtc-builtins64_135.dll").is_file()
with os.add_dll_directory(str(folder)):
    dll = c.WinDLL(str(folder / "nvrtc.dll"))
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
