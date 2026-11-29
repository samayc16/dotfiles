// A counter for the Sim<Dut> checks: counts rising edges while en is high, calls $finish in
// the edge that makes count == LIMIT, and $error in the edge that makes count == ERROR_AT
// (0 disables either).
module counter #(
    parameter int LIMIT    = 0,
    parameter int ERROR_AT = 0
) (
    input  logic       clk,
    input  logic       rst_n,
    input  logic       en,
    output logic [7:0] count
);
  always_ff @(posedge clk or negedge rst_n)
    if (!rst_n) count <= '0;
    else if (en) count <= count + 8'd1;

  always_ff @(posedge clk)
    if (rst_n && en) begin
      if (LIMIT != 0 && count == 8'(LIMIT - 1)) $finish;
      if (ERROR_AT != 0 && count == 8'(ERROR_AT - 1)) $error("counter reached %0d", ERROR_AT);
    end
endmodule
