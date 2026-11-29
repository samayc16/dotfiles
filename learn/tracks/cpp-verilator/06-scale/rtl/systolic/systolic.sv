// An output-stationary N x N systolic array: C = A * B, one beat k per cycle. Read-only.
// The array skews the rows and columns internally: beat k of every row and column is
// presented in the same cycle. out_valid pulses 2N-1 ticks after the tick that carried
// in_last; c then holds C until the next clear.
module systolic #(
    parameter int N  = 4,
    parameter int DW = 8,
    parameter int AW = 16
) (
    input  logic                   clk,
    input  logic                   rst_n,
    input  logic                   clear,      // zero every accumulator at this edge
    input  logic                   in_valid,   // a_col and b_row carry beat k
    input  logic                   in_last,    // ... and it is the last beat
    input  logic [N-1:0][DW-1:0]   a_col,      // a_col[i] = A[i][k], signed Q2.6
    input  logic [N-1:0][DW-1:0]   b_row,      // b_row[j] = B[k][j], signed Q2.6
    output logic                   out_valid,  // one tick: c holds C = A * B
    output logic [N*N-1:0][AW-1:0] c           // c[i*N + j] = C[i][j], signed Q4.12
);
  logic [DW-1:0] a_skew[N][N], b_skew[N][N];  // [lane][stage]
  logic          v_skew[N][N];
  logic [DW-1:0] a_h[N][N+1], b_v[N+1][N];
  logic          v_h[N][N+1];
  logic [AW-1:0] acc[N][N];
  localparam int Lat = 2 * N;
  logic [Lat-1:0] last_pipe;

  // Row i (and column i) enters i+1 cycles late, so beat k meets PE(i,j) at cycle k+i+j+1.
  for (genvar i = 0; i < N; i++) begin : g_skew
    always_ff @(posedge clk or negedge rst_n)
      if (!rst_n) begin
        for (int s = 0; s < N; s++) begin
          a_skew[i][s] <= '0;
          b_skew[i][s] <= '0;
          v_skew[i][s] <= 1'b0;
        end
      end else begin
        a_skew[i][0] <= a_col[i];
        b_skew[i][0] <= b_row[i];
        v_skew[i][0] <= in_valid;
        for (int s = 1; s < N; s++) begin
          a_skew[i][s] <= a_skew[i][s-1];
          b_skew[i][s] <= b_skew[i][s-1];
          v_skew[i][s] <= v_skew[i][s-1];
        end
      end
    assign a_h[i][0] = a_skew[i][i];
    assign v_h[i][0] = v_skew[i][i];
    assign b_v[0][i] = b_skew[i][i];
  end

  for (genvar i = 0; i < N; i++) begin : g_row
    for (genvar j = 0; j < N; j++) begin : g_col
      pe #(.DW(DW), .AW(AW)) u_pe (
          .clk, .rst_n, .clear,
          .v_in(v_h[i][j]), .a_in(a_h[i][j]), .b_in(b_v[i][j]),
          .v_out(v_h[i][j+1]), .a_out(a_h[i][j+1]), .b_out(b_v[i+1][j]),
          .acc(acc[i][j]));
      assign c[i*N+j] = acc[i][j];
    end
  end

  always_ff @(posedge clk or negedge rst_n)
    if (!rst_n) last_pipe <= '0;
    else last_pipe <= {last_pipe[Lat-2:0], in_valid && in_last};
  assign out_valid = last_pipe[Lat-1];
endmodule
