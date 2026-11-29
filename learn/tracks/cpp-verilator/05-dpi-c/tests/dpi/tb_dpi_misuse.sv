// Stage 5: misuse of the model's C ABI. Every case must be reported through tb_error, or
// refused with its failure value, and nothing may crash. Read-only; PREFIX Vtb_dpi as well.
module tb_dpi_misuse;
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

  int errors = 0, failures = 0;
  string last_error = "";

  function void tb_error(input string msg);
    errors++;
    last_error = msg;
  endfunction

  function automatic bit has(input string s, input string part);
    for (int i = 0; i + part.len() <= s.len(); i++)
      if (s.substr(i, i + part.len() - 1) == part) return 1'b1;
    return 1'b0;
  endfunction

  // One case: ok, and the last tb_error contains `want` ("" when none may be reported).
  task automatic expect_case(input string name, input bit ok, input string want, input int seen);
    if (ok && (want == "" ? seen == 0 : seen > 0 && has(last_error, want)))
      $display("  ✓ %s", name);
    else begin
      failures++;
      $display("  ✗ %s: tb_error said \"%s\" (%0d call(s)); expected %s", name, last_error, seen,
               want == "" ? "no report" : {"a report containing \"", want, "\""});
    end
  endtask

  initial begin : run
    static bit [31:0] up[3:9] = '{1, 2, 3, 4, 5, 6, 7};
    static bit [31:0] down[9:3] = '{9, 8, 7, 6, 5, 4, 3};
    static bit [31:0] none[];
    chandle a, b, bad;
    int n, mark;

    mark = errors;
    bad = fifo_model_new(3);
    expect_case("an unsupported depth gives null", bad == null, "no model for depth 3",
                errors - mark);

    a = fifo_model_new(4);
    b = fifo_model_new(5);
    mark = errors;
    n = fifo_model_push_all(a, up);
    expect_case("[3:9] into depth 4: 4 accepted, 3 dropped", n == 4, "3 of 7 dropped",
                errors - mark);
    mark = errors;
    n = fifo_model_check(a, 32'd1, 1'b1, 1'b0, 4);
    expect_case("[3:9] pushes in SV order: 1 comes out first", n == 0, "", errors - mark);

    mark = errors;
    n = fifo_model_push_all(b, down);
    expect_case("[9:3] into depth 5: 5 accepted", n == 5, "2 of 7 dropped", errors - mark);
    mark = errors;
    n = fifo_model_check(b, 32'd9, 1'b1, 1'b0, 5);
    expect_case("[9:3] pushes in SV order: 9 comes out first", n == 0, "", errors - mark);

    mark = errors;
    n = fifo_model_push_all(a, none);
    expect_case("an empty array pushes nothing", n == 0, "", errors - mark);

    mark = errors;
    n = fifo_model_check(b, 32'd8, 1'b1, 1'b0, 5);
    expect_case("a wrong dout is reported", n == 1, "dout", errors - mark);

    fifo_model_free(a);
    mark = errors;
    n = fifo_model_check(a, 32'd0, 1'b0, 1'b1, 0);
    expect_case("check after free is reported", n == 1, "unknown or freed handle", errors - mark);
    mark = errors;
    fifo_model_step(a, 1'b1, 32'd1, 1'b0);
    expect_case("step after free is reported", 1'b1, "fifo_model_step: unknown or freed handle",
                errors - mark);
    mark = errors;
    n = fifo_model_push_all(a, up);
    expect_case("push_all after free returns -1", n == -1, "", errors - mark);
    mark = errors;
    fifo_model_free(a);
    expect_case("a double free is reported", 1'b1, "fifo_model_free: unknown or freed handle",
                errors - mark);
    mark = errors;
    n = fifo_model_check(null, 32'd0, 1'b0, 1'b1, 0);
    expect_case("a null handle is reported", n == 1, "unknown or freed handle", errors - mark);

    n = fifo_model_live();
    expect_case("one handle is still live", n == 1, "", 0);
    fifo_model_free(b);
    n = fifo_model_live();
    expect_case("none after the last free", n == 0, "", 0);

    if (failures == 0) begin
      $display("ALL TESTS PASSED");
      $finish;
    end else begin
      $fatal(1, "FAILED: %0d case(s)", failures);
    end
  end
endmodule
