// Siblings share the name column, but each group owns its trailing commas.
(* astli_fmt_regions *)
module bridge (
  // Clocks
    input logic clk_i,
    input logic axi_clk_i,

  // Resets
    input logic rst_ni,
    input logic axi_rst_ni,

  // AXI
    // Write
      // AW
        input logic [31:0] awaddr_i,
        input logic [2:0] awprot_i, // protection
        output logic awready_o, // handshake
      // W
        input logic [7:0] wdata_i,
        output logic wready_o,

  // GPIO
    inout wire [15:0] gpio_io,
    output logic gpio_en_o
);
endmodule

// Dimensions, default expressions and their internal commas belong to the port.
interface pins (
// > Packed
input logic [1:0][31:0] a[4][N],
output logic [15:0][7:0] lanes[8],
// > Debug
inout wire pad_io,
input logic test_i = `DEFAULT(A,B),
input logic enable_i = 0,
// > Status
output pkg::flag_t done_o,
output pkg::flag_t last_without_comma_o
);
endinterface

// The conditional branches keep their own commas, even the leading one.
module conditional (
  input wire clk_i,
`ifdef BUS
  // > Bus
  input logic [`WIDTH-1:0] data_i,
  output logic ack_o,
`else
  input logic fallback_i,
`endif
  output logic ready_o
`ifdef EXTRA
  , inout wire pad_io
`endif
);
endmodule

// Inherited declarations, signed types and skipped text.
module inherited (
  input logic a_i, other_i,
  input logic signed [3:0] data_i,
  output logic signed [15:0] total_o,
  (* astli_fmt_skip *) input wire   skip_i,
  inout wire [7:0] pins_io,
  output wire [7:0] pins_o
);
endmodule

// Net keywords occupy the type column and simple packed ranges start together.
module mixed (
  input logic [7:0] data_i,
  inout wire [15:0] bus_io,
  output logic ready_o,
  input wire logic [3:0] mode_i,
  output logic done_o
);
endmodule
