(* astli_fmt_regions *)
module queue;
  // > Request queue
    // > Storage
request_t [DEPTH-1:0] fifo;
request_status_t [DEPTH-1:0] status;
request_status_t [DEPTH-1:0] next_status;
logic [DEPTH-1:0] enabled;
    // > Pointers
logic [$clog2(DEPTH)-1:0] head;
logic [$clog2(DEPTH)-1:0] tail;

  // Matrix
    pkg::data_t [3:0][31:0] data;
    logic signed [15:0][3:0] mask;
    wire [3:0][7:0] strobe [N];
    logic valid;

logic [7:0] plain;
entry_t [7:0] raw;
endmodule
