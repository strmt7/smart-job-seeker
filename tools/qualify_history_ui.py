"""Bounded Windows host memory observations for qualification runs."""
from collections import deque
import ctypes
import threading
import time
from owned_process import _MemoryStatus


class RamSamples:
    """Whole-host minimum across the run, with a bounded recent sample history."""
    def __init__(self):
        """Initialize the bounded whole-host RAM sampling owner without starting it.

        Returns:
            None; prepares native observation and worker state.

        Raises:
            OSError: Native Windows memory API unavailable.
        """
        self.stop = threading.Event()
        self.samples = deque(maxlen=900)
        self.observed_count = 0
        self.minimum_available_bytes = None
        self.errors = []
        self.started = time.monotonic()
        self.kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        self.kernel.GlobalMemoryStatusEx.argtypes = [ctypes.POINTER(_MemoryStatus)]
        self.kernel.GlobalMemoryStatusEx.restype = ctypes.c_int
        self.thread = threading.Thread(target=self.observe, name="history-ui-ram", daemon=True)

    def observe(self):
        """Collect timed whole-host physical RAM observations until the stop signal.

        Returns:
            None; retains minimum, bounded recent samples and errors.
        """
        while not self.stop.is_set():
            status = _MemoryStatus(length=ctypes.sizeof(_MemoryStatus))
            if self.kernel.GlobalMemoryStatusEx(ctypes.byref(status)):
                available = status.available_physical
                self.observed_count += 1
                if self.minimum_available_bytes is None or available < self.minimum_available_bytes:
                    self.minimum_available_bytes = available
                self.samples.append({
                    "milliseconds": round((time.monotonic() - self.started) * 1000),
                    "available_bytes": available,
                    "total_bytes": status.total_physical,
                })
            elif len(self.errors) < 3:
                self.errors.append(ctypes.get_last_error())
            if self.stop.wait(0.5):
                break

    def finish(self):
        """Stop and collect the owned host RAM sampling thread.

        Returns:
            Observation scope, total count, minimum, bounded samples and errors.

        Raises:
            RuntimeError: Sampler did not stop within the collection limit.
        """
        self.stop.set()
        self.thread.join(timeout=2)
        if self.thread.is_alive():
            raise RuntimeError("The host RAM sampler did not stop")
        return {
            "scope": "sampled whole-host physical RAM",
            "interval_ms": 500,
            "count": len(self.samples),
            "observed_count": self.observed_count,
            "minimum_available_bytes": self.minimum_available_bytes,
            "errors": self.errors,
            "samples": list(self.samples),
        }
