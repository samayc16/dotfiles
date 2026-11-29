`timescale 1ns/1ps
module counter (
  input  wire       clk,
  input  wire       rst_n,
  input  wire       en,
  output reg  [7:0] count,
  output wire       wrap
);
  assign wrap = (count == 8'hff) & en;
  always @(posedge clk or negedge rst_n)
    if (!rst_n)  count <= 8'd0;
    else if (en) count <= count + 8'd1;
endmodule

module tb;
  reg clk = 0, rst_n = 0, en = 0;
  wire [7:0] count;
  wire wrap;
  wire [3:0] nib;
  real r = 0.5;
  integer cycles = 0;
  wire [3:0] zbus;
  assign zbus = en ? 4'b1010 : 4'bzzzz;
  assign nib = count[3:0];
  counter dut (.clk(clk), .rst_n(rst_n), .en(en),
               .count(count), .wrap(wrap));
  always #5 clk = ~clk;
  always @(posedge clk) cycles <= cycles + 1;
  initial begin
`ifdef VERILATOR
    $dumpfile("verilator_counter.vcd");
`else
    $dumpfile("icarus_counter.vcd");
`endif
    $dumpvars(0, tb);
    #12 rst_n = 1;
    #10 en = 1;
    #40 en = 0; r = 1.25;
    #20 en = 1;
    #30 $finish;
  end
endmodule
