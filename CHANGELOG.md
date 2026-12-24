# Changes in 3.1.7

- The Devices table shows configured clock locks and offsets first. When settings are missing, an A suffix identifies a reading from the NVIDIA driver.
- Extended GPU Info separates configured and measured clocks. Voltage and hotspot temperature appear when the driver provides a reading for that device.
- The statistics view separates user and developer active time and acknowledged work. The activity log can pause independently while mining continues.
- HiveOS stores theme and fee checkpoints under the miner log directory. The upgrade guide covers migration from older installations.
