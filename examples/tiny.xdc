# Made-up Xilinx XDC for the TINY15 example package.
set_property PACKAGE_PIN A2 [get_ports clk]
set_property -dict {PACKAGE_PIN A3 IOSTANDARD LVCMOS33} [get_ports led0]
set_property PACKAGE_PIN B1 [get_ports "led1"]
set_property -dict { PACKAGE_PIN B2 \
    IOSTANDARD LVCMOS33 } [get_ports {data0}]
set_property PACKAGE_PIN C1 [get_ports {data1}]   ;# trailing comment
set_property PACKAGE_PIN C2 [get_ports data2]
set_property PACKAGE_PIN D3 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports clk]
create_clock -period 37.037 [get_ports clk]
