// Stage 5: the FIFO RTL checked against the C++ golden model through DPI-C.
// Read-only. Built with PREFIX Vtb_dpi, so its DPI header is Vtb_dpi__Dpi.h.
module tb_dpi;
  // The C ABI of the C++ model; tb/dpi/fifo_dpi.cpp implements it.
  import "DPI-C" context function chandle fifo_model_new(input int depth);
  import "DPI-C" context function void fifo_model_free(input chandle h);
  import "DPI-C" context function void fifo_model_step(input chandle h, input bit push,
                                                       input bit [31:0] din, input bit pop);
  import "DPI-C" context function int fifo_model_check(input chandle h, input logic [31:0] dout,
                                                       input logic full, input logic empty,
                                                       input int count);
  import "DPI-C" function int fifo_model_push_all(input chandle h, input bit [31:0] data[]);
  import "DPI-C" function int fifo_model_live();
  export "DPI-C" function tb_error;

  localparam int W = 8, DEPTH = 5, CYCLES = 600;
  logic clk, rst_n, push, pop;
  logic [W-1:0] din, dout;
  logic full, empty;
  logic [$clog2(DEPTH+1)-1:0] count;
  int errors = 0;
  int cycle = 0;

  fifo #(.W(W), .DEPTH(DEPTH)) dut (.*);
  initial clk = 1'b0;
  always #5 clk = ~clk;

  function void tb_error(input string msg);
    errors++;
    $display("[cycle %0d] ERROR %s", cycle, msg);
  endfunction

  initial begin : run
    chandle model;
    {rst_n, push, pop, din} = '0;
    model = fifo_model_new(DEPTH);
    if (model == null) $fatal(1, "fifo_model_new(%0d) returned null", DEPTH);
    #12 rst_n = 1'b1;
    repeat (CYCLES) begin
      @(negedge clk);
      // fill-heavy, drain-heavy, then balanced
      push = 1'($urandom_range(0, 99) < (cycle < 200 ? 80 : cycle < 400 ? 20 : 50));
      pop = 1'($urandom_range(0, 99) < (cycle < 200 ? 20 : cycle < 400 ? 80 : 50));
      din = W'($urandom_range(1, 255));
      #1 void'(fifo_model_check(model, 32'(dout), full, empty, 32'(count)));
      @(posedge clk);
      fifo_model_step(model, push, 32'(din), pop);
      cycle++;
    end
    fifo_model_free(model);
    if (fifo_model_live() != 0) tb_error($sformatf("%0d model handle(s) leaked", fifo_model_live()));
    if (errors == 0) begin
      $display("ALL TESTS PASSED (%0d cycles)", cycle);
      $finish;
    end else begin
      $fatal(1, "FAILED with %0d errors", errors);
    end
  end
endmodule
