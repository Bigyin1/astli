(* astli_fmt_regions *)
package bus_pkg;
  // > Bus sizes
    // > Address
localparam int ADDR_WIDTH = 32;
localparam int ID_WIDTH = 4;
    // > Data
localparam int DATA_WIDTH = 64;
localparam int STRB_WIDTH = DATA_WIDTH / 8;

  // > Channel types
    // > Request
typedef logic [ADDR_WIDTH-1:0] addr_t;
typedef struct packed {
addr_t addr;
logic write;
} req_t;
    // > Response
typedef enum logic [1:0] {OK, RETRY, ERROR} resp_t;

  // Counters
    int issued;
    int completed;
  function automatic int outstanding();
return issued-completed;
  endfunction

`ifdef BUS_TRACE
  // > Trace
logic enabled;
logic [DATA_WIDTH-1:0] last_data;
`else
logic disabled;
`endif

  // > Status
localparam int IDLE = 0;
localparam int BUSY = 1;
endpackage

module client;
logic ready;
endmodule
