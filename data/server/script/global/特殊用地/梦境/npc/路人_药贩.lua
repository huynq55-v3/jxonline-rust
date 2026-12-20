-- 梦境 路人_药贩.lua  商人NPC

function main()
	Say("Hành tẩu giang hồ, nên mua ít thương dược phòng khi hoạn nạn!",2,"Giao dịch/buy_yes","Không giao dịch/no")	
end

function buy_yes()
	Sale(42)
end

function no()
end
