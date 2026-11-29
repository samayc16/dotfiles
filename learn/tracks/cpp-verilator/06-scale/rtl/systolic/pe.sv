// One processing element of the systolic array: multiplies the operands flowing through it
// and accumulates the full-precision product, saturating to AW bits. Read-only.
module pe #(
    parameter int DW = 8,   // operand width (signed Q2.6 by default)
    parameter int AW = 16   // accumulator width (signed Q4.12 by default)
) (
    input  logic                 clk,
    input  logic                 rst_n,
    input  logic                 clear,   // zero the accumulator at this edge
    input  logic                 v_in,    // a_in and b_in carry a beat
    input  logic signed [DW-1:0] a_in,
    input  logic signed [DW-1:0] b_in,
    output logic                 v_out,
    output logic signed [DW-1:0] a_out,   // a_in one cycle later, to the right
    output logic signed [DW-1:0] b_out,   // b_in one cycle later, downwards
    output logic signed [AW-1:0] acc
);
  localparam logic signed [AW:0] Max = (AW+1)'((1 <<< (AW - 1)) - 1);
  localparam logic signed [AW:0] Min = -(AW+1)'(1 <<< (AW - 1));
  logic signed [2*DW-1:0] prod;
  logic signed [AW:0] sum;
  assign prod = a_in * b_in;
  assign sum  = (AW+1)'(acc) + (AW+1)'(prod);

  always_ff @(posedge clk or negedge rst_n)
    if (!rst_n) begin
      {v_out, a_out, b_out} <= '0;
      acc <= '0;
    end else begin
      v_out <= v_in;
      a_out <= a_in;
      b_out <= b_in;
      if (clear) acc <= '0;
      else if (v_in) acc <= (sum > Max) ? AW'(Max) : (sum < Min) ? AW'(Min) : AW'(sum);
    end
endmodule
