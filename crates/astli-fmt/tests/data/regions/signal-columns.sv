// Related groups share a name column. Each group pads its own bounds and semicolons.
(* astli_fmt_regions *)
module signals;
  // Control
    logic enable;
    logic [5:0] state;
    logic [15:0] counter;

  // Data
    logic valid;
    logic [0:7] data;
    logic [127:10] data_buffer;

    // Internal
      logic [WIDTH-1:0] data_q;
      logic [BUFFER_WIDTH-1:0] buffer_q;
    logic done;
  logic outside;

  // Matrices
    logic [3:0][7:0] matrix_a;
    logic [15:0][127:0] matrix_b;
    logic [7:0] memory[0:255];
    logic [7:0] data_vec[N][M];
    logic [3:0] queue[$];
    logic [3:0] lookup[string];
    logic [3:0] dynamic_array[];
  // End
  assign done=enable;
endmodule

// Different type prefixes must not move padding into the right bound.
module mixed_types;
  logic [3:0] a;
  logic signed [15:0] b;
  logic signed [3:11] c;
endmodule

// Standalone macros and opaque declarations do not set the name column.
module macros;
  // Registers
    logic [7:0] data_d;
    `FF(data_q,data_d,'0)
    logic [31:0] count_d;
    `CHECK(data_q);
    logic flag;
    `TYPE(X,Y) signal_q;
    `BUS_TYPE [3:0] word;
    logic [`WIDTH-1:0] a;
    logic [`LEN(N)-1:0] b;
    logic [$clog2(N)-1:0] index;
    logic [pkg::W-1:0] `NAME(data);
  logic outside;
endmodule
